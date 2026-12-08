use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil};

use crate::actions::social;
use crate::models::{CalendarFeed, User};

#[laravel::query]
pub struct CalendarFilters {
    #[validate(regex(r"\A\d{4}-(0[1-9]|1[0-2])\z"))]
    month: Option<String>,
}

/// The month view in the user's own timezone, so an event late in the evening lands on the day
/// the user experiences it rather than the UTC day.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<CalendarFilters>,
) -> laravel::Result<Page> {
    let timezone = zone_name(&user.timezone);
    let today = laravel::now().in_tz(timezone)?.date();
    let first = month_start(filters.month.as_deref()).unwrap_or_else(|| today.first_of_month());
    let next = first.checked_add(1.month())?;
    let items = social::calendar(user.id, midnight(first, timezone)?, midnight(next, timezone)?).await?;
    let has_feed = CalendarFeed::query()
        .filter(CalendarFeed::user_id.eq(user.id))
        .exists()
        .await?;

    Ok(inertia::render(
        "social/Calendar",
        props! {
            month => first.strftime("%Y-%m").to_string(),
            previous_month => first.checked_sub(1.month())?.strftime("%Y-%m").to_string(),
            next_month => next.strftime("%Y-%m").to_string(),
            today => today.to_string(),
            timezone,
            items,
            has_feed,
        },
    ))
}

pub(crate) fn feed_url(token: &str) -> String {
    format!(
        "{}/calendar/feeds/{token}.ics",
        laravel::config().app.url.trim_end_matches('/')
    )
}

fn month_start(month: Option<&str>) -> Option<civil::Date> {
    month.and_then(|month| format!("{month}-01").parse::<civil::Date>().ok())
}

/// The user's zone if it's one we know, so a stale or hand-edited value can't break the page.
fn zone_name(timezone: &str) -> &str {
    if laravel::now().in_tz(timezone).is_ok() {
        timezone
    } else {
        "UTC"
    }
}

pub(crate) fn midnight(date: civil::Date, timezone: &str) -> laravel::Result<Timestamp> {
    Ok(date.in_tz(timezone)?.timestamp())
}
