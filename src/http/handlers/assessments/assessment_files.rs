//! Files on a submission: learner uploads, marker feedback attachments (documents, audio, video),
//! and PDF annotations, plus the annotated PDF download.

use laravel::http::{Download, UploadedFile};
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use serde_json::{Value, json};

use super::{authorize_manage, ensure, invalid};
use crate::actions::assessments::workflow;
use crate::models::{Assessment, AssessmentFile, AssessmentSubmission, Course, FileRole, SubmissionAnnotation, User};
use crate::support::annotated_pdf::{self, PageAnnotations};
use crate::support::storage as private_storage;

/// Who may see a file: course staff always; the learner only their own submission's files, and
/// feedback files or annotations only once the mark is released.
async fn authorize_file(user: &User, course: &Course, file: &AssessmentFile) -> laravel::Result<AssessmentSubmission> {
    let submission = AssessmentSubmission::find_or_fail(file.submission_id.or_abort(404)?).await?;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id && file.assessment_id == assessment.id)?;

    if user.can(crate::models::CoursePolicy::manage, course).await? {
        return Ok(submission);
    }
    let owns = submission.user_id == user.id || learner_submission_for(&submission, user.id).await?.is_some();
    ensure(owns)?;
    if file.role == FileRole::Feedback {
        ensure(workflow::is_released(&learner_view(&submission, user.id).await?))?;
    }

    Ok(submission)
}

/// Team files live on the lead submission; teammates reach them through their linked copy.
async fn learner_submission_for(
    lead: &AssessmentSubmission,
    user_id: i64,
) -> laravel::Result<Option<AssessmentSubmission>> {
    AssessmentSubmission::query()
        .filter(AssessmentSubmission::team_submission_id.eq(lead.id) & AssessmentSubmission::user_id.eq(user_id))
        .first()
        .await
}

async fn learner_view(submission: &AssessmentSubmission, user_id: i64) -> laravel::Result<AssessmentSubmission> {
    if submission.user_id == user_id {
        return Ok(submission.clone());
    }
    learner_submission_for(submission, user_id).await?.or_abort(404)
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_file: AssessmentFile,
) -> laravel::Result<FileResponse> {
    authorize_file(&user, &course, &assessment_file).await?;

    let disk = storage::disk(&private_storage::private())?;
    let response = if assessment_file.is_pdf() || assessment_file.media_kind().is_some() {
        disk.response(&assessment_file.path)?
    } else {
        disk.download(&assessment_file.path)?
    };
    Ok(response.name(assessment_file.name.clone()))
}

#[laravel::input]
#[validate(authenticated)]
pub struct FeedbackFiles {
    #[validate(
        required,
        max_items(5),
        each(
            mimes(
                "pdf", "doc", "docx", "txt", "zip", "png", "jpg", "mp3", "m4a", "wav", "ogg", "mp4", "webm", "mov"
            ),
            max_kilobytes(15360)
        )
    )]
    pub files: Vec<UploadedFile>,
}

/// Attaches feedback files (annotated documents, audio or video comments) to a submission.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
    Valid(form): Valid<FeedbackFiles>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(assessment_submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;

    for file in &form.files {
        let path = file
            .store(format!("assessment-feedback/{}", assessment.id))
            .disk(private_storage::private())
            .await?;
        create!(AssessmentFile {
            assessment_id: assessment.id,
            submission_id: assessment_submission.id,
            uploaded_by_id: user.id,
            role: FileRole::Feedback,
            path,
            name: safe_name(file.client_name()),
            size: file.size() as i64,
        })
        .await?;
    }

    inertia::flash("toast", "Feedback files attached.")?;
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_file: AssessmentFile,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    authorize_file(&user, &course, &assessment_file).await?;
    if assessment_file.role != FileRole::Feedback {
        return Err(invalid("file", "Only feedback files can be removed."));
    }

    storage::disk(&private_storage::private())?
        .delete(&assessment_file.path)
        .await?;
    assessment_file.delete().await?;

    inertia::flash("toast", "Feedback file removed.")?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct PageAnnotationsForm {
    #[validate(required, min_value(1), max_value(2000))]
    pub page: i32,
    #[serde(default)]
    pub items: Value,
}

/// Saves the marker's annotations on one PDF page. JSON endpoint used by the in-browser grader.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_file: AssessmentFile,
    Valid(form): Valid<PageAnnotationsForm>,
) -> laravel::Result<Json<Value>> {
    authorize_manage(&user, &course).await?;
    authorize_file(&user, &course, &assessment_file).await?;
    let items = sanitize(&form.items).map_err(|message| invalid("items", message))?;

    let existing = SubmissionAnnotation::query()
        .filter(SubmissionAnnotation::file_id.eq(assessment_file.id) & SubmissionAnnotation::page.eq(form.page))
        .first()
        .await?;
    match existing {
        Some(mut row) => {
            laravel::model::update!(row {
                items: items.clone(),
                updated_by_id: user.id,
            })
            .await?;
        }
        None => {
            create!(SubmissionAnnotation {
                file_id: assessment_file.id,
                page: form.page,
                items: items.clone(),
                updated_by_id: user.id,
            })
            .await?;
        }
    }

    Ok(Json(
        json!({ "saved": true, "page": form.page, "count": items.as_array().map_or(0, Vec::len) }),
    ))
}

/// Downloads the PDF with annotations burned in and a numbered comment appendix.
pub async fn download(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_file: AssessmentFile,
) -> laravel::Result<Download> {
    let submission = authorize_file(&user, &course, &assessment_file).await?;
    if !user.can(crate::models::CoursePolicy::manage, &course).await? {
        ensure(workflow::is_released(&learner_view(&submission, user.id).await?))?;
    }
    ensure(assessment_file.is_pdf())?;

    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    let bytes = storage::disk(&private_storage::private())?
        .get(&assessment_file.path)
        .await?;
    let pages: Vec<PageAnnotations> = SubmissionAnnotation::query()
        .filter(SubmissionAnnotation::file_id.eq(assessment_file.id))
        .order_by(SubmissionAnnotation::page.asc())
        .get()
        .await?
        .into_iter()
        .map(|row| PageAnnotations {
            page: row.page.max(1) as u32,
            items: row.items,
        })
        .collect();

    let rendered = annotated_pdf::render(&bytes, &pages, &assessment.title).map_err(|_| {
        invalid(
            "file",
            "This PDF can't be annotated (it may be encrypted). Download the original instead.",
        )
    })?;
    let stem = assessment_file.name.trim_end_matches(".pdf").trim_end_matches(".PDF");

    Ok(Download::new(format!("{stem}-annotated.pdf"), rendered).content_type("application/pdf"))
}

/// Keeps only well-formed drawing items with bounded sizes, so stored JSON stays small and safe.
fn sanitize(items: &Value) -> Result<Value, &'static str> {
    let Some(items) = items.as_array() else {
        return Ok(json!([]));
    };
    if items.len() > 500 {
        return Err("Too many annotations on one page.");
    }
    let unit = |value: Option<&Value>| value.and_then(Value::as_f64).map(|v| v.clamp(0.0, 1.0)).unwrap_or(0.0);

    let mut clean = Vec::with_capacity(items.len());
    for item in items {
        let kind = item.get("type").and_then(Value::as_str).unwrap_or_default();
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(|id| id.chars().take(40).collect::<String>())
            .unwrap_or_default();
        let entry = match kind {
            "comment" => json!({
                "id": id, "type": "comment", "x": unit(item.get("x")), "y": unit(item.get("y")),
                "text": item.get("text").and_then(Value::as_str).unwrap_or_default().chars().take(2000).collect::<String>(),
            }),
            "highlight" => json!({
                "id": id, "type": "highlight", "x": unit(item.get("x")), "y": unit(item.get("y")),
                "w": unit(item.get("w")), "h": unit(item.get("h")),
            }),
            "stamp" => json!({
                "id": id, "type": "stamp", "x": unit(item.get("x")), "y": unit(item.get("y")),
                "stamp": item.get("stamp").and_then(Value::as_str).filter(|stamp| ["tick", "cross", "question", "star"].contains(stamp)).unwrap_or("tick"),
            }),
            "draw" => {
                let points: Vec<Value> = item
                    .get("points")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(1000)
                    .filter_map(|point| {
                        let pair = point.as_array()?;
                        Some(json!([unit(pair.first()), unit(pair.get(1))]))
                    })
                    .collect();
                json!({ "id": id, "type": "draw", "points": points })
            }
            _ => continue,
        };
        clean.push(entry);
    }

    Ok(Value::Array(clean))
}

pub(crate) fn safe_name(name: &str) -> String {
    let name: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("file")
        .chars()
        .filter(|character| !character.is_control())
        .take(200)
        .collect();
    if name.trim().is_empty() {
        "file".to_owned()
    } else {
        name
    }
}
