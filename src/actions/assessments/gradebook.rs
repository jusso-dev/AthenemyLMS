use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::scoring;
use crate::models::{
    Aggregation, Assessment, AssessmentSubmission, AssessmentType, Course, Enrollment, GradeCategory, GradeLetter,
    GradeOverride, GradeScale, SubmissionStatus,
};

/// The letter scale a course uses until its teacher sets one.
pub const DEFAULT_LETTERS: &[(&str, i32)] = &[("A", 90), ("B", 80), ("C", 70), ("D", 60), ("F", 0)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Weighting {
    #[default]
    Equal,
    Points,
}

/// Which learners to build rows for.
#[derive(Clone, Copy, Debug)]
pub enum Learners {
    All,
    Only(i64),
    Page { offset: u64, limit: u64 },
}

/// Restricts gradebook rows to members of these groups when set.
pub type GroupFilter<'a> = Option<&'a [i64]>;

#[derive(Serialize)]
pub struct Column {
    pub id: i64,
    pub title: String,
    pub kind: AssessmentType,
    pub points: i64,
    pub passing_score: i32,
    pub required: bool,
    pub category_id: Option<i64>,
    pub weight: i32,
    pub scale: Option<Vec<String>>,
    pub hidden_until: Option<laravel::time::Timestamp>,
    pub workflow: bool,
}

#[derive(Clone, Serialize)]
pub struct Category {
    pub id: Option<i64>,
    pub name: String,
    pub weight: i32,
    pub aggregation: Aggregation,
}

#[derive(Clone, Serialize)]
pub struct Letter {
    pub letter: String,
    pub min_score: i32,
}

#[derive(Clone, Serialize)]
pub struct Cell {
    pub score: Option<i32>,
    pub passed: bool,
    pub pending: bool,
    pub attempts: usize,
    /// Marked but not yet released to the learner.
    pub unreleased: bool,
    pub overridden: bool,
    pub locked: bool,
    /// The scale item the score stands for, on scale-graded items.
    pub scale_label: Option<String>,
}

#[derive(Serialize)]
pub struct Row {
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub completion: u8,
    pub cells: Vec<Cell>,
    pub categories: Vec<Option<i32>>,
    pub overall: Option<i32>,
    pub letter: Option<String>,
    pub overall_overridden: bool,
}

#[derive(Serialize)]
pub struct Gradebook {
    pub columns: Vec<Column>,
    pub categories: Vec<Category>,
    pub letters: Vec<Letter>,
    pub rows: Vec<Row>,
    pub total: u64,
}

/// Learners × graded assessments with each learner's effective grade, weighted category
/// subtotals, and overall course grade with its letter.
pub async fn for_course(course: &Course, weighting: Weighting, learners: Learners) -> laravel::Result<Gradebook> {
    for_course_in_groups(course, weighting, learners, None).await
}

/// The gradebook limited to members of the given groups (for group-filtered and separate-groups views).
pub async fn for_course_in_groups(
    course: &Course,
    weighting: Weighting,
    learners: Learners,
    groups: GroupFilter<'_>,
) -> laravel::Result<Gradebook> {
    let assessments = graded_assessments(course.id).await?;
    let points = assessment_points(&assessments).await?;
    let categories = categories(course.id, &assessments).await?;
    let letters = letters(course.id).await?;
    let scales = scales(&assessments).await?;

    let (user_ids, total) = learner_ids(course.id, learners, groups).await?;
    let mut enrollments = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id) & Enrollment::user_id.is_in(user_ids.clone()))
        .with(Enrollment::user)
        .get()
        .await?;
    enrollments.sort_by_key(|enrollment| user_ids.iter().position(|id| *id == enrollment.user_id));

    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.is_in(assessments.keys()))
        .filter(AssessmentSubmission::user_id.is_in(user_ids.clone()))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .order_by(AssessmentSubmission::attempt_number.asc())
        .get()
        .await?;
    let mut by_learner: HashMap<(i64, i64), Vec<&AssessmentSubmission>> = HashMap::new();
    for submission in &submissions {
        by_learner
            .entry((submission.user_id, submission.assessment_id))
            .or_default()
            .push(submission);
    }
    let completion = completion(course.id, &user_ids).await?;
    let overrides = GradeOverride::query()
        .filter(GradeOverride::course_id.eq(course.id) & GradeOverride::user_id.is_in(user_ids.clone()))
        .get()
        .await?;
    let override_for = |user_id: i64, key: &str| {
        overrides
            .iter()
            .find(|row| row.user_id == user_id && row.item_key == key)
    };

    let columns: Vec<Column> = assessments
        .iter()
        .map(|assessment| Column {
            id: assessment.id,
            title: assessment.title.clone(),
            kind: assessment.kind,
            points: points.get(&assessment.id).copied().unwrap_or(0),
            passing_score: assessment.passing_score,
            required: assessment.required_for_completion,
            category_id: assessment
                .grade_category_id
                .filter(|id| categories.iter().any(|category| category.id == Some(*id))),
            weight: assessment.grade_weight.max(0),
            scale: assessment
                .scale_id
                .and_then(|id| scales.get(&id))
                .map(GradeScale::labels),
            hidden_until: assessment.grades_hidden_until,
            workflow: assessment.marking_workflow,
        })
        .collect();

    let rows = enrollments
        .iter()
        .map(|enrollment| {
            let cells: Vec<Cell> = assessments
                .iter()
                .map(|assessment| {
                    let attempts = by_learner
                        .get(&(enrollment.user_id, assessment.id))
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    let mut cell = cell(assessment, attempts);
                    if let Some(row) = override_for(enrollment.user_id, &GradeOverride::key_for(Some(assessment.id))) {
                        cell.locked = row.locked;
                        if let Some(score) = row.score {
                            cell.score = Some(score);
                            cell.passed = score >= assessment.passing_score;
                            cell.pending = false;
                            cell.unreleased = false;
                            cell.overridden = true;
                        }
                    }
                    if let Some(scale) = assessment.scale_id.and_then(|id| scales.get(&id)) {
                        cell.scale_label = cell.score.and_then(|score| scale.label(scale.nearest(score)));
                    }
                    cell
                })
                .collect();
            let subtotals: Vec<Option<i32>> = categories
                .iter()
                .map(|category| {
                    let (columns, cells) = in_category(&columns, &cells, category.id);
                    aggregate(&columns, &cells, category.aggregation, weighting)
                })
                .collect();
            let course_override = override_for(enrollment.user_id, "course").and_then(|row| row.score);
            let overall = course_override.or_else(|| overall(&columns, &cells, &categories, &subtotals, weighting));

            Row {
                user_id: enrollment.user_id,
                name: enrollment.user.name.clone(),
                email: enrollment.user.email.clone(),
                completion: completion.get(&enrollment.user_id).copied().unwrap_or(0),
                letter: overall.map(|score| letter_for(&letters, score)),
                categories: subtotals,
                overall,
                overall_overridden: course_override.is_some(),
                cells,
            }
        })
        .collect();

    Ok(Gradebook {
        columns,
        categories,
        letters,
        rows,
        total,
    })
}

pub fn letter_for(letters: &[Letter], score: i32) -> String {
    letters
        .iter()
        .find(|letter| score >= letter.min_score)
        .or(letters.last())
        .map(|letter| letter.letter.clone())
        .unwrap_or_default()
}

/// The course's letter scale, highest boundary first.
pub async fn letters(course_id: i64) -> laravel::Result<Vec<Letter>> {
    let custom = GradeLetter::query()
        .filter(GradeLetter::course_id.eq(course_id))
        .order_by(GradeLetter::min_score.desc())
        .get()
        .await?;

    Ok(if custom.is_empty() {
        DEFAULT_LETTERS
            .iter()
            .map(|(letter, min_score)| Letter {
                letter: (*letter).to_owned(),
                min_score: *min_score,
            })
            .collect()
    } else {
        custom
            .into_iter()
            .map(|letter| Letter {
                letter: letter.letter,
                min_score: letter.min_score,
            })
            .collect()
    })
}

pub fn csv_header(gradebook: &Gradebook) -> String {
    let mut header = vec![
        "Learner".to_owned(),
        "Email".to_owned(),
        "Lesson completion %".to_owned(),
    ];
    header.extend(gradebook.columns.iter().map(|column| column.title.clone()));
    header.extend(
        gradebook
            .categories
            .iter()
            .map(|category| format!("{} ({}%)", category.name, category.weight)),
    );
    header.push("Course grade %".to_owned());
    header.push("Letter".to_owned());

    csv_line(&header) + "\r\n"
}

pub fn csv_rows(gradebook: &Gradebook) -> String {
    let mut out = String::new();
    for row in &gradebook.rows {
        let mut fields = vec![row.name.clone(), row.email.clone(), row.completion.to_string()];
        fields.extend(
            row.cells
                .iter()
                .map(|cell| match (&cell.scale_label, cell.score, cell.pending) {
                    (Some(label), _, _) => label.clone(),
                    (None, Some(score), _) => score.to_string(),
                    (None, None, true) => "pending".to_owned(),
                    (None, None, false) => String::new(),
                }),
        );
        fields.extend(
            row.categories
                .iter()
                .map(|score| score.map(|score| score.to_string()).unwrap_or_default()),
        );
        fields.push(row.overall.map(|grade| grade.to_string()).unwrap_or_default());
        fields.push(row.letter.clone().unwrap_or_default());
        out.push_str(&csv_line(&fields));
        out.push_str("\r\n");
    }

    out
}

pub fn to_csv(gradebook: &Gradebook) -> String {
    csv_header(gradebook) + &csv_rows(gradebook)
}

/// A learner's grade on one item from their released submissions. Marks still in the workflow
/// show as pending (and unreleased) rather than counting toward the course grade.
fn cell(assessment: &Assessment, attempts: &[&AssessmentSubmission]) -> Cell {
    let graded: Vec<&AssessmentSubmission> = attempts
        .iter()
        .copied()
        .filter(|submission| submission.status != SubmissionStatus::Submitted)
        .collect();
    let scores: Vec<i32> = graded.iter().map(|submission| submission.score).collect();
    let score = scoring::effective_score(assessment.grading_method, &scores);

    Cell {
        score,
        passed: graded.iter().any(|submission| submission.passed),
        pending: attempts
            .iter()
            .any(|submission| submission.status == SubmissionStatus::Submitted),
        attempts: attempts.len(),
        unreleased: attempts
            .iter()
            .any(|submission| submission.status == SubmissionStatus::Submitted && submission.graded_at.is_some()),
        overridden: false,
        locked: false,
        scale_label: None,
    }
}

/// A category subtotal using the category's own aggregation, or the gradebook toggle when it
/// inherits.
fn aggregate(columns: &[&Column], cells: &[&Cell], aggregation: Aggregation, weighting: Weighting) -> Option<i32> {
    match aggregation {
        Aggregation::Inherit => average(columns, cells, weighting),
        Aggregation::Mean => average(columns, cells, Weighting::Equal),
        Aggregation::Natural => average(columns, cells, Weighting::Points),
        Aggregation::SimpleWeightedMean => {
            let graded: Vec<(&&Column, &&Cell)> = columns
                .iter()
                .zip(cells)
                .filter(|(_, cell)| cell.score.is_some())
                .collect();
            let (columns, cells): (Vec<&Column>, Vec<&Cell>) = graded.into_iter().map(|(a, b)| (*a, *b)).unzip();
            average(&columns, &cells, Weighting::Points)
        }
        Aggregation::WeightedMean => {
            if columns.is_empty() || cells.iter().all(|cell| cell.score.is_none()) {
                return None;
            }
            let (mut earned, mut weight) = (0_i64, 0_i64);
            for (column, cell) in columns.iter().zip(cells) {
                let w = i64::from(column.weight.max(0));
                earned += i64::from(cell.score.unwrap_or(0)) * w;
                weight += w;
            }
            (weight > 0).then(|| ((earned + weight / 2) / weight) as i32)
        }
    }
}

async fn scales(assessments: &[Assessment]) -> laravel::Result<HashMap<i64, GradeScale>> {
    let ids: Vec<i64> = assessments
        .iter()
        .filter_map(|assessment| assessment.scale_id)
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(GradeScale::query()
        .filter(GradeScale::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|scale| (scale.id, scale))
        .collect())
}

fn in_category<'a>(
    columns: &'a [Column],
    cells: &'a [Cell],
    category: Option<i64>,
) -> (Vec<&'a Column>, Vec<&'a Cell>) {
    columns
        .iter()
        .zip(cells)
        .filter(|(column, _)| column.category_id == category)
        .unzip()
}

/// Missing grades count as zero so the overall grade reflects the whole course, not just the
/// work handed in so far...
fn average(columns: &[&Column], cells: &[&Cell], weighting: Weighting) -> Option<i32> {
    if columns.is_empty() || cells.iter().all(|cell| cell.score.is_none()) {
        return None;
    }

    let (mut earned, mut weight) = (0_i64, 0_i64);
    for (column, cell) in columns.iter().zip(cells) {
        let w = match weighting {
            Weighting::Equal => 1,
            Weighting::Points => column.points.max(1),
        };
        earned += i64::from(cell.score.unwrap_or(0)) * w;
        weight += w;
    }

    Some(((earned + weight / 2) / weight) as i32)
}

/// Without categories every item counts directly. With categories, each one contributes its
/// subtotal times its weight, and categories with no items drop out of the denominator...
fn overall(
    columns: &[Column],
    cells: &[Cell],
    categories: &[Category],
    subtotals: &[Option<i32>],
    weighting: Weighting,
) -> Option<i32> {
    if categories.is_empty() {
        let columns: Vec<&Column> = columns.iter().collect();
        let cells: Vec<&Cell> = cells.iter().collect();
        return average(&columns, &cells, weighting);
    }
    if cells.iter().all(|cell| cell.score.is_none()) {
        return None;
    }

    let (mut earned, mut weight) = (0_i64, 0_i64);
    for (category, subtotal) in categories.iter().zip(subtotals) {
        let has_items = columns.iter().any(|column| column.category_id == category.id);
        if !has_items || category.weight <= 0 {
            continue;
        }
        earned += i64::from(subtotal.unwrap_or(0)) * i64::from(category.weight);
        weight += i64::from(category.weight);
    }

    (weight > 0).then(|| ((earned + weight / 2) / weight) as i32)
}

/// The course's categories, plus an implicit "Uncategorised" bucket holding the remaining weight
/// when any graded item isn't in a category.
async fn categories(course_id: i64, assessments: &[Assessment]) -> laravel::Result<Vec<Category>> {
    let defined = GradeCategory::query()
        .filter(GradeCategory::course_id.eq(course_id))
        .order_by(GradeCategory::position.asc())
        .order_by(GradeCategory::id.asc())
        .get()
        .await?;
    if defined.is_empty() {
        return Ok(Vec::new());
    }

    let mut categories: Vec<Category> = defined
        .iter()
        .map(|category| Category {
            id: Some(category.id),
            name: category.name.clone(),
            weight: category.weight,
            aggregation: category.aggregation,
        })
        .collect();
    let uncategorised = assessments.iter().any(|assessment| {
        assessment
            .grade_category_id
            .is_none_or(|id| !defined.iter().any(|category| category.id == id))
    });
    if uncategorised {
        let used: i32 = defined.iter().map(|category| category.weight.max(0)).sum();
        categories.push(Category {
            id: None,
            name: "Uncategorised".to_owned(),
            weight: (100 - used).max(0),
            aggregation: Aggregation::Inherit,
        });
    }

    Ok(categories)
}

/// One page (or all) of the course's active learners, ordered by name, and how many there are.
async fn learner_ids(course_id: i64, learners: Learners, groups: GroupFilter<'_>) -> laravel::Result<(Vec<i64>, u64)> {
    let all_groups = groups.is_none();
    let mut group_ids = groups.map(<[i64]>::to_vec).unwrap_or_default();
    group_ids.push(-1);
    if let Learners::Only(user_id) = learners {
        let enrolled = Enrollment::query()
            .filter(Enrollment::course_id.eq(course_id) & Enrollment::user_id.eq(user_id))
            .filter(Enrollment::role.eq("student"))
            .exists()
            .await?;
        return Ok(if enrolled { (vec![user_id], 1) } else { (Vec::new(), 0) });
    }

    let (offset, limit) = match learners {
        Learners::Page { offset, limit } => (offset as i64, limit as i64),
        _ => (0, i64::MAX),
    };
    let ids = db::query!(
        "SELECT e.user_id FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
           AND ({all_groups} OR EXISTS (SELECT 1 FROM course_group_members m
                                        WHERE m.user_id = e.user_id AND m.course_group_id IN ({...group_ids})))
         ORDER BY lower(u.name), u.id
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<i64>()
    .await?;
    let total = db::query!(
        "SELECT COUNT(*) FROM enrollments e
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
           AND ({all_groups} OR EXISTS (SELECT 1 FROM course_group_members m
                                        WHERE m.user_id = e.user_id AND m.course_group_id IN ({...group_ids})))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    Ok((ids, total.max(0) as u64))
}

/// Lesson completion percentage for every learner on the page in one query.
async fn completion(course_id: i64, user_ids: &[i64]) -> laravel::Result<HashMap<i64, u8>> {
    let mut percent = HashMap::new();
    if user_ids.is_empty() {
        return Ok(percent);
    }

    for row in db::query!(
        "WITH visible AS (
             SELECT l.id FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND l.visible AND s.visible
         )
         SELECT lp.user_id, COUNT(*) AS done, (SELECT COUNT(*) FROM visible) AS total
         FROM lesson_progress lp
         WHERE lp.lesson_id IN (SELECT id FROM visible) AND lp.completed_at IS NOT NULL
           AND lp.user_id IN ({...user_ids})
         GROUP BY lp.user_id"
    )
    .select()
    .await?
    {
        let user_id: i64 = row.try_get("user_id")?;
        let done: i64 = row.try_get("done")?;
        let total: i64 = row.try_get("total")?;
        if total > 0 {
            percent.insert(user_id, ((done * 100) / total).min(100) as u8);
        }
    }

    Ok(percent)
}

async fn graded_assessments(course_id: i64) -> laravel::Result<Vec<Assessment>> {
    Assessment::query()
        .filter(Assessment::course_id.eq(course_id))
        .filter(Assessment::kind.ne(AssessmentType::Survey))
        .order_by(Assessment::position.asc())
        .order_by(Assessment::id.asc())
        .get()
        .await
}

async fn assessment_points(assessments: &[Assessment]) -> laravel::Result<HashMap<i64, i64>> {
    let ids: Vec<i64> = assessments.keys();
    let mut points = HashMap::new();
    if ids.is_empty() {
        return Ok(points);
    }

    for row in db::query!(
        "SELECT assessment_id, SUM(points)::bigint AS points FROM (
            SELECT assessment_id, points FROM assessment_questions WHERE assessment_id IN ({...ids})
            UNION ALL
            SELECT assessment_id, points FROM rubric_criteria WHERE assessment_id IN ({...ids})
         ) items GROUP BY assessment_id"
    )
    .select()
    .await?
    {
        points.insert(row.try_get("assessment_id")?, row.try_get("points")?);
    }

    Ok(points)
}

fn csv_line(fields: &[String]) -> String {
    fields
        .iter()
        .map(|field| {
            let field = if field.starts_with(['=', '+', '-', '@']) {
                format!("'{field}")
            } else {
                field.clone()
            };
            if field.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", field.replace('"', "\"\""))
            } else {
                field
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(id: i64, category_id: Option<i64>) -> Column {
        Column {
            id,
            title: format!("Item {id}"),
            kind: AssessmentType::Quiz,
            points: 10,
            passing_score: 50,
            required: false,
            category_id,
            weight: 1,
            scale: None,
            hidden_until: None,
            workflow: false,
        }
    }

    fn graded(score: i32) -> Cell {
        Cell {
            score: Some(score),
            passed: true,
            pending: false,
            attempts: 1,
            unreleased: false,
            overridden: false,
            locked: false,
            scale_label: None,
        }
    }

    #[test]
    fn weighted_categories_drive_the_course_total() {
        let columns = vec![column(1, Some(1)), column(2, Some(2)), column(3, Some(2))];
        let cells = vec![graded(100), graded(50), graded(70)];
        let categories = vec![
            Category {
                id: Some(1),
                name: "Quizzes".into(),
                weight: 25,
                aggregation: Aggregation::Inherit,
            },
            Category {
                id: Some(2),
                name: "Assignments".into(),
                weight: 75,
                aggregation: Aggregation::Inherit,
            },
        ];
        let subtotals = vec![Some(100), Some(60)];

        assert_eq!(
            overall(&columns, &cells, &categories, &subtotals, Weighting::Equal),
            Some(70)
        );
    }

    #[test]
    fn category_aggregations_differ_on_missing_and_weighted_items() {
        let mut heavy = column(2, None);
        heavy.points = 30;
        heavy.weight = 3;
        let light = column(1, None);
        let columns = [&light, &heavy];
        let missing = Cell {
            score: None,
            ..graded(0)
        };
        let full = graded(100);

        assert_eq!(
            aggregate(&columns, &[&full, &missing], Aggregation::Mean, Weighting::Equal),
            Some(50)
        );
        assert_eq!(
            aggregate(&columns, &[&full, &missing], Aggregation::Natural, Weighting::Equal),
            Some(25)
        );
        assert_eq!(
            aggregate(
                &columns,
                &[&full, &missing],
                Aggregation::SimpleWeightedMean,
                Weighting::Equal
            ),
            Some(100)
        );
        assert_eq!(
            aggregate(
                &columns,
                &[&missing, &full],
                Aggregation::WeightedMean,
                Weighting::Equal
            ),
            Some(75)
        );
    }

    #[test]
    fn letters_pick_the_highest_boundary_reached() {
        let letters: Vec<Letter> = DEFAULT_LETTERS
            .iter()
            .map(|(letter, min_score)| Letter {
                letter: (*letter).into(),
                min_score: *min_score,
            })
            .collect();

        assert_eq!(letter_for(&letters, 95), "A");
        assert_eq!(letter_for(&letters, 80), "B");
        assert_eq!(letter_for(&letters, 12), "F");
    }
}
