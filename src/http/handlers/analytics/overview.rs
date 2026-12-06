use laravel::inertia::{self, Page, props};
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::analytics::{self, COURSE_SORTS};
use crate::models::User;

const PER_PAGE: u64 = 20;

#[laravel::query]
#[derive(Serialize)]
pub struct OverviewFilters {
    #[validate(one_of("title", "learners", "active_30d", "completions", "completion_rate", "avg_progress"))]
    sort: Option<String>,
    #[validate(one_of("asc", "desc"))]
    direction: Option<String>,
    #[validate(one_of("day", "week", "month"))]
    period: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<OverviewFilters>,
) -> laravel::Result<Page> {
    let course_ids = analytics::managed_course_ids(&user).await?;
    laravel::abort_unless(user.can_teach() || !course_ids.is_empty(), 403)?;

    let sort = filters
        .sort
        .clone()
        .filter(|sort| COURSE_SORTS.contains(&sort.as_str()))
        .unwrap_or_else(|| "learners".into());
    let descending = filters.direction.as_deref() != Some("asc");
    let period = filters.period.clone().unwrap_or_else(|| "week".into());
    let periods = if period == "day" { 30 } else { 12 };

    let page = pagination::current_page();
    let offset = ((page - 1) * PER_PAGE) as i64;
    let rows = analytics::course_metrics(&course_ids, &sort, descending, PER_PAGE as i64, offset).await?;
    let courses = Paginator::new(rows, course_ids.len() as u64, PER_PAGE, page).appends(&filters);
    let revenue = analytics::revenue(&course_ids).await?;

    Ok(inertia::render(
        "analytics/Overview",
        props! {
            totals => analytics::totals(&course_ids).await?,
            revenue => analytics::revenue_by_currency(&revenue),
            timeline => analytics::timeline(&course_ids, &period, periods).await?,
            courses,
            sort,
            direction => if descending { "desc" } else { "asc" },
            period,
        },
    ))
}
