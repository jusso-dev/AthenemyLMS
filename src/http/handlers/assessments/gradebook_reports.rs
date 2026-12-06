//! Gradebook reports beyond the grader view: one learner's user report, the grade history audit
//! trail, an XLSX export, and CSV grade import.

use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use rust_xlsxwriter::{Format, Workbook};
use serde_json::json;

use super::course_assessments::course_summary;
use super::grade_overrides::{self, OverrideForm};
use super::gradebook::GradebookFilters;
use super::{authorize_manage, invalid};
use crate::actions::assessments::gradebook::{self, Learners};
use crate::models::{Course, Enrollment, GradeHistory, User};

/// Every graded item for one learner, with overrides, locks, and their grade history.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params((_, learner_id)): Params<(String, i64)>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    let learner = User::find_or_fail(learner_id).await?;
    laravel::abort_if(!Enrollment::has_access(learner.id, course.id).await?, 404)?;

    let book = gradebook::for_course(&course, gradebook::Weighting::Equal, Learners::Only(learner.id)).await?;
    let row = book.rows.into_iter().next();
    let history = history_rows(&course, Some(learner.id), 200).await?;

    Ok(inertia::render(
        "assessments/UserReport",
        props! {
            course => course_summary(&course),
            learner => json!({ "id": learner.id, "name": learner.name, "email": learner.email }),
            columns => book.columns,
            categories => book.categories,
            row,
            history,
        },
    ))
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    Ok(inertia::render(
        "assessments/GradeHistory",
        props! {
            course => course_summary(&course),
            history => history_rows(&course, None, 500).await?,
        },
    ))
}

/// The gradebook as an Excel workbook, numbers as numbers so spreadsheets can sum them.
pub async fn export(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<GradebookFilters>,
) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;
    let book = gradebook::for_course(&course, filters.weighting, Learners::All).await?;

    let bytes = xlsx(&book).map_err(|error| laravel::Error::msg(error.to_string()))?;
    Ok(Download::new(format!("{}-gradebook.xlsx", course.slug), bytes)
        .content_type("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"))
}

fn xlsx(book: &gradebook::Gradebook) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut workbook = Workbook::new();
    let bold = Format::new().set_bold();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Grades")?;

    let mut header = vec![
        "Learner".to_owned(),
        "Email".to_owned(),
        "Lesson completion %".to_owned(),
    ];
    header.extend(book.columns.iter().map(|column| column.title.clone()));
    header.extend(
        book.categories
            .iter()
            .map(|category| format!("{} ({}%)", category.name, category.weight)),
    );
    header.push("Course grade %".to_owned());
    header.push("Letter".to_owned());
    for (col, title) in header.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, safe_cell(title), &bold)?;
    }

    for (index, row) in book.rows.iter().enumerate() {
        let r = index as u32 + 1;
        sheet.write_string(r, 0, safe_cell(&row.name))?;
        sheet.write_string(r, 1, safe_cell(&row.email))?;
        sheet.write_number(r, 2, f64::from(row.completion))?;
        let mut col = 3_u16;
        for cell in &row.cells {
            match (&cell.scale_label, cell.score) {
                (Some(label), _) => {
                    sheet.write_string(r, col, safe_cell(label))?;
                }
                (None, Some(score)) => {
                    sheet.write_number(r, col, f64::from(score))?;
                }
                (None, None) if cell.pending => {
                    sheet.write_string(r, col, "pending")?;
                }
                _ => {}
            }
            col += 1;
        }
        for subtotal in &row.categories {
            if let Some(score) = subtotal {
                sheet.write_number(r, col, f64::from(*score))?;
            }
            col += 1;
        }
        if let Some(overall) = row.overall {
            sheet.write_number(r, col, f64::from(overall))?;
        }
        if let Some(letter) = &row.letter {
            sheet.write_string(r, col + 1, safe_cell(letter))?;
        }
    }
    sheet.set_freeze_panes(1, 1)?;
    sheet.set_column_width(0, 24)?;
    sheet.set_column_width(1, 28)?;

    workbook.save_to_buffer()
}

fn safe_cell(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@']) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct GradeImport {
    #[validate(required, extensions("csv", "txt"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

/// Imports grades from a CSV with an `Email` column and one column per item titled like the
/// gradebook export. Blank cells are left alone; numbers become overrides.
pub async fn import(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<GradeImport>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    let bytes = form.file.bytes().await?;
    let text = String::from_utf8_lossy(&bytes);
    let mut rows = parse_csv(text.trim_start_matches('\u{feff}'));
    if rows.is_empty() {
        return Err(invalid("file", "The file is empty."));
    }
    let header = rows.remove(0);
    let Some(email_col) = header
        .iter()
        .position(|title| title.trim().eq_ignore_ascii_case("email"))
    else {
        return Err(invalid(
            "file",
            "Add an Email column so grades can be matched to learners.",
        ));
    };

    let book = gradebook::for_course(&course, gradebook::Weighting::Equal, Learners::Only(0)).await?;
    let mut targets: Vec<(usize, Option<i64>)> = Vec::new();
    for (index, title) in header.iter().enumerate() {
        let title = title.trim();
        if title.eq_ignore_ascii_case("course grade %") {
            targets.push((index, None));
        } else if let Some(column) = book.columns.iter().find(|column| column.title.trim() == title) {
            targets.push((index, Some(column.id)));
        }
    }
    if targets.is_empty() {
        return Err(invalid("file", "No columns match items in this gradebook."));
    }

    let (mut updated, mut skipped) = (0, 0);
    for row in rows.iter().take(5000) {
        let Some(email) = row.get(email_col).map(|email| email.trim().to_lowercase()) else {
            continue;
        };
        let Some(learner) = User::query().filter(User::email.eq(email.as_str())).first().await? else {
            skipped += 1;
            continue;
        };
        for (index, assessment_id) in &targets {
            let Some(value) = row
                .get(*index)
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
            else {
                continue;
            };
            let Ok(score) = value.trim_end_matches('%').parse::<f64>() else {
                skipped += 1;
                continue;
            };
            let result = grade_overrides::apply(
                &course,
                &user,
                OverrideForm {
                    user_id: learner.id,
                    assessment_id: *assessment_id,
                    score: Some(score.round().clamp(0.0, 100.0) as i32),
                    locked: None,
                    clear: false,
                    feedback: None,
                },
            )
            .await;
            match result {
                Ok(_) => updated += 1,
                Err(_) => skipped += 1,
            }
        }
    }

    inertia::flash("toast", format!("Imported {updated} grade(s); skipped {skipped}."))?;
    Ok(Redirect::back())
}

async fn history_rows(course: &Course, user_id: Option<i64>, limit: u64) -> laravel::Result<Vec<serde_json::Value>> {
    let mut query = GradeHistory::query().filter(GradeHistory::course_id.eq(course.id));
    if let Some(user_id) = user_id {
        query = query.filter(GradeHistory::user_id.eq(user_id));
    }
    let rows = query.order_by(GradeHistory::id.desc()).limit(limit).get().await?;
    let mut ids: Vec<i64> = rows
        .iter()
        .flat_map(|row| [Some(row.user_id), row.actor_id])
        .flatten()
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let names: std::collections::HashMap<i64, String> = User::query()
        .filter(User::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect();
    let titles: std::collections::HashMap<i64, String> = crate::models::Assessment::query()
        .filter(crate::models::Assessment::course_id.eq(course.id))
        .get()
        .await?
        .into_iter()
        .map(|assessment| (assessment.id, assessment.title))
        .collect();

    Ok(rows
        .iter()
        .map(|row| {
            json!({
                "id": row.id,
                "learner": names.get(&row.user_id),
                "user_id": row.user_id,
                "item": row.assessment_id.and_then(|id| titles.get(&id).cloned()).unwrap_or_else(|| "Course total".into()),
                "action": row.action,
                "old_score": row.old_score,
                "new_score": row.new_score,
                "actor": row.actor_id.and_then(|id| names.get(&id).cloned()),
                "note": row.note,
                "at": row.created_at,
            })
        })
        .collect())
}

/// A small RFC 4180 reader: quoted fields, doubled quotes, and CRLF or LF line endings.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();

    while let Some(character) = chars.next() {
        match (quoted, character) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, other) => field.push(other),
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|value| !value.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                }
                row.clear();
            }
            (false, other) => field.push(other),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::parse_csv;

    #[test]
    fn parses_quoted_csv() {
        let rows = parse_csv("Email,\"Essay, final\"\r\na@b.test,\"8\"\"5\"\n\nc@d.test,70");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0][1], "Essay, final");
        assert_eq!(rows[1][1], "8\"5");
        assert_eq!(rows[2], vec!["c@d.test", "70"]);
    }
}
