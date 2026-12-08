use std::collections::{HashMap, HashSet};

use laravel::inertia::{self, Page, props};
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use serde::Serialize;

use super::authorize_manage;
use crate::actions::analytics::{self, LearnerProgress, Risk};
use crate::models::{Course, User};

const PER_PAGE: u64 = 25;

#[derive(Serialize)]
struct LearnerRow {
    #[serde(flatten)]
    progress: LearnerProgress,
    risk: Risk,
    completed_lessons: Vec<i64>,
}

const AT_RISK_PREVIEW: i64 = 10;

#[laravel::query]
#[derive(Serialize)]
pub struct ReportFilters {
    #[serde(default)]
    pub risk: bool,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let now = laravel::now().timestamp();
    let page = pagination::current_page();
    let total = analytics::learner_count(course.id, filters.risk, now).await?;
    let learners = analytics::learner_progress(
        course.id,
        filters.risk,
        now,
        PER_PAGE as i64,
        ((page - 1) * PER_PAGE) as i64,
    )
    .await?;
    let user_ids: Vec<i64> = learners.iter().map(|learner| learner.user_id).collect();
    let mut completed: HashMap<i64, HashSet<i64>> = HashMap::new();

    for row in analytics::completed_lessons(course.id, &user_ids).await? {
        completed.entry(row.user_id).or_default().insert(row.lesson_id);
    }

    let lessons = analytics::lesson_columns(course.id).await?;
    let rows: Vec<LearnerRow> = learners
        .into_iter()
        .map(|progress| {
            let done = completed.remove(&progress.user_id).unwrap_or_default();
            LearnerRow {
                risk: progress.risk(now),
                completed_lessons: lessons
                    .iter()
                    .map(|lesson| lesson.id)
                    .filter(|id| done.contains(id))
                    .collect(),
                progress,
            }
        })
        .collect();

    let at_risk = at_risk(course.id, now).await?;
    let at_risk_total = analytics::learner_count(course.id, true, now).await?;
    let revenue = analytics::revenue(&[course.id]).await?;

    Ok(inertia::render(
        "analytics/CourseReport",
        props! {
            course => serde_json::json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            totals => analytics::totals(&[course.id]).await?,
            revenue => analytics::revenue_by_currency(&revenue),
            lessons,
            learners => Paginator::new(rows, total as u64, PER_PAGE, page).appends(&filters),
            at_risk,
            at_risk_total,
            risk_only => filters.risk,
        },
    ))
}

/// The first few at-risk learners for the summary card; the full list is the `?risk=1` filter.
async fn at_risk(course_id: i64, now: laravel::time::Timestamp) -> laravel::Result<Vec<serde_json::Value>> {
    let flagged = analytics::learner_progress(course_id, true, now, AT_RISK_PREVIEW, 0).await?;

    Ok(flagged
        .into_iter()
        .filter_map(|learner| match learner.risk(now) {
            Risk::OnTrack => None,
            risk => Some(serde_json::json!({
                "user_id": learner.user_id,
                "name": learner.name,
                "email": learner.email,
                "progress": learner.progress,
                "last_active_at": learner.last_active_at,
                "due_at": learner.due_at,
                "risk": risk,
            })),
        })
        .collect())
}
