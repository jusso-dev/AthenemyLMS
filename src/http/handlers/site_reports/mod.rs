use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;
use serde_json::json;

use crate::actions::site_reports::{LogFilters, Source};
use crate::actions::{audit, site_reports};
use crate::models::{AdminPolicy, Course, CoursePolicy, User};

#[laravel::query]
#[derive(Serialize)]
pub struct LogQuery {
    #[validate(one_of("learning", "audit", "request"))]
    source: Option<String>,
    user: Option<i64>,
    course: Option<i64>,
    #[validate(max_length(100))]
    action: Option<String>,
    from: Option<civil::Date>,
    to: Option<civil::Date>,
    #[default = 1]
    #[validate(min_value(1))]
    page: i64,
    #[serde(default)]
    live: bool,
}

/// Site-wide logs: learning events, audit trail and request logs with filters; `live` limits it
/// to the last five minutes for the auto-refreshing view.
pub async fn logs(Authenticated(user): Authenticated<User>, Query(query): Query<LogQuery>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let from = if query.live {
        Some((laravel::now() - 5.minutes()).timestamp())
    } else {
        query
            .from
            .map(|date| date.in_tz("UTC"))
            .transpose()?
            .map(|zoned| zoned.timestamp())
    };
    let to = query
        .to
        .map(|date| date.tomorrow().and_then(|next| next.in_tz("UTC")))
        .transpose()?
        .map(|zoned| zoned.timestamp());
    let filters = LogFilters {
        source: Source::parse(query.source.as_deref()),
        user_id: query.user,
        course_id: query.course,
        action: query.action.clone().filter(|action| !action.trim().is_empty()),
        from,
        to,
        page: query.page,
    };
    let (entries, total) = site_reports::logs(&filters).await?;
    let per_page = site_reports::per_page();

    Ok(inertia::render(
        "reports/Logs",
        props! {
            entries,
            filters => query,
            pagination => json!({ "page": filters.page, "per_page": per_page, "total": total, "last_page": ((total + per_page - 1) / per_page).max(1) }),
        },
    ))
}

#[laravel::query]
pub struct ActiveUsersQuery {
    #[default = 30]
    #[validate(min_value(1), max_value(365))]
    days: i64,
}

pub async fn active_users(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ActiveUsersQuery>,
) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;
    let series = site_reports::active_users(query.days).await?;

    Ok(inertia::render(
        "reports/ActiveUsers",
        props! { series, days => query.days },
    ))
}

pub async fn config_changes(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;
    let changes = site_reports::config_changes().await?;

    Ok(inertia::render("reports/ConfigChanges", props! { changes }))
}

/// Course participation, for teachers and site admins.
pub async fn participation(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;
    let learners = site_reports::participation(course.id).await?;

    Ok(inertia::render(
        "reports/Participation",
        props! { course => json!({ "id": course.id, "title": course.title, "slug": course.slug }), learners },
    ))
}

pub async fn health(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;
    let health = site_reports::health().await?;

    Ok(inertia::render("reports/Health", props! { health }))
}

/// Retries one failed job from the health dashboard.
pub async fn retry_failed_job(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Redirect> {
    user.authorize(AdminPolicy::administer, ()).await?;
    let retried = site_reports::retry_failed_job(id).await?;
    laravel::abort_unless(retried, 404)?;
    audit::log(None, Some(user.id), "queue.job_retried", "failed_job", id, json!({})).await?;

    Ok(Redirect::to("/dashboard/admin/health").with("status", "Job pushed back onto the queue."))
}
