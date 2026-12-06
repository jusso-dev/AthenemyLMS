//! Inline gradebook edits: override a learner's grade on an item or the course total, lock it
//! against regrading, and clear an override to fall back to the computed grade.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::{authorize_manage, invalid};
use crate::actions::assessments::workflow::{self, Change};
use crate::actions::events::{self, NewEvent};
use crate::models::{Assessment, Course, Enrollment, GradeOverride, User};

#[laravel::input]
#[validate(authenticated)]
pub struct OverrideForm {
    #[validate(required)]
    pub user_id: i64,
    /// Omit for the course total.
    pub assessment_id: Option<i64>,
    #[validate(min_value(0), max_value(100))]
    pub score: Option<i32>,
    pub locked: Option<bool>,
    #[serde(default)]
    pub clear: bool,
    #[validate(max_length(2000))]
    pub feedback: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<OverrideForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    let outcome = apply(&course, &user, form).await?;

    inertia::flash("toast", outcome)?;
    Ok(Redirect::back())
}

/// Applies one gradebook edit; shared with CSV grade import.
pub(crate) async fn apply(course: &Course, actor: &User, form: OverrideForm) -> laravel::Result<&'static str> {
    if !Enrollment::has_access(form.user_id, course.id).await? {
        return Err(invalid("user_id", "Choose a learner enrolled in this course."));
    }
    if let Some(assessment_id) = form.assessment_id {
        let assessment = Assessment::find(assessment_id).await?;
        if assessment.is_none_or(|assessment| assessment.course_id != course.id) {
            return Err(invalid("assessment_id", "Choose an item from this course."));
        }
    }

    let key = GradeOverride::key_for(form.assessment_id);
    let existing = GradeOverride::query()
        .filter(GradeOverride::course_id.eq(course.id) & GradeOverride::user_id.eq(form.user_id))
        .filter(GradeOverride::item_key.eq(key.as_str()))
        .first()
        .await?;
    let old = existing.as_ref().and_then(|row| row.score);

    if form.clear {
        if let Some(row) = existing {
            row.delete().await?;
            workflow::history(Change {
                course_id: course.id,
                assessment_id: form.assessment_id,
                user_id: form.user_id,
                submission_id: None,
                action: "override_cleared",
                old_score: old,
                new_score: None,
                actor_id: Some(actor.id),
                note: None,
            })
            .await?;
        }
        return Ok("Override cleared.");
    }

    let locked = form
        .locked
        .unwrap_or_else(|| existing.as_ref().is_some_and(|row| row.locked));
    let score = form.score.or(old);
    if score.is_none() && !locked {
        return Err(invalid("score", "Enter a grade between 0 and 100."));
    }
    match existing {
        Some(mut row) => {
            update!(row {
                score,
                locked,
                feedback: form.feedback.or(row.feedback.clone()),
                overridden_by_id: actor.id,
            })
            .await?;
        }
        None => {
            create!(GradeOverride {
                course_id: course.id,
                assessment_id: form.assessment_id,
                user_id: form.user_id,
                item_key: key.as_str(),
                score,
                locked,
                feedback: form.feedback,
                overridden_by_id: actor.id,
            })
            .await?;
        }
    }

    if score != old {
        workflow::history(Change {
            course_id: course.id,
            assessment_id: form.assessment_id,
            user_id: form.user_id,
            submission_id: None,
            action: "overridden",
            old_score: old,
            new_score: score,
            actor_id: Some(actor.id),
            note: None,
        })
        .await?;
        events::record(NewEvent {
            kind: "grade.overridden",
            organization_id: course.organization_id,
            user_id: Some(form.user_id),
            course_id: Some(course.id),
            payload: json!({
                "course": { "id": course.id, "title": course.title },
                "item": { "key": key, "assessment_id": form.assessment_id },
                "old_score": old,
                "score": score,
                "locked": locked,
                "overridden_by": actor.id,
            }),
            idempotency_key: Some(format!(
                "grade.overridden:{}:{}:{key}:{}",
                course.id,
                form.user_id,
                laravel::now().timestamp()
            )),
        })
        .await?;
    } else if locked {
        workflow::history(Change {
            course_id: course.id,
            assessment_id: form.assessment_id,
            user_id: form.user_id,
            submission_id: None,
            action: "locked",
            old_score: old,
            new_score: score,
            actor_id: Some(actor.id),
            note: None,
        })
        .await?;
    }

    Ok(if locked {
        "Grade saved and locked."
    } else {
        "Grade overridden."
    })
}
