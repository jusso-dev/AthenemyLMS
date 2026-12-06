use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil};
use laravel::url;

use crate::actions::social;
use crate::http::handlers::social::calendar_feeds;
use crate::models::User;

#[laravel::query]
pub struct CalendarFilters {
    #[validate(regex(r"\A\d{4}-(0[1-9]|1[0-2])\z"))]
    month: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<CalendarFilters>,
) -> laravel::Result<Page> {
    let first = month_start(filters.month.as_deref());
    let next = first.checked_add(1.month())?;
    let items = social::calendar(user.id, midnight(first)?, midnight(next)?).await?;

    Ok(inertia::render(
        "social/Calendar",
        props! {
            month => first.strftime("%Y-%m").to_string(),
            previous_month => first.checked_sub(1.month())?.strftime("%Y-%m").to_string(),
            next_month => next.strftime("%Y-%m").to_string(),
            today => laravel::time::today().to_string(),
            items,
            feed_url => url::signed_route(calendar_feeds::show, user.id)?,
        },
    ))
}

fn month_start(month: Option<&str>) -> civil::Date {
    month
        .and_then(|month| format!("{month}-01").parse::<civil::Date>().ok())
        .unwrap_or_else(|| laravel::time::today().first_of_month())
}

pub(crate) fn midnight(date: civil::Date) -> laravel::Result<Timestamp> {
    Ok(date.in_tz("UTC")?.timestamp())
}
