use laravel::prelude::*;
use laravel::time::{Dates, ToSpan};

use crate::actions::social::{self, CalendarItem};
use crate::models::User;
use crate::support::social::{CalendarEvent, ics};

/// A subscribable iCalendar feed. Calendar apps can't sign in, so the route requires a signed URL
/// that names the user.
pub async fn show(user: User) -> laravel::Result<Response> {
    let now = laravel::now();
    let items = social::calendar(
        user.id,
        now.minus(30.days()).timestamp(),
        now.plus(365.days()).timestamp(),
    )
    .await?;
    let events: Vec<CalendarEvent> = items.iter().map(event).collect();

    Ok(ics("Athenemy", &events).with_headers([
        ("content-type", "text/calendar; charset=utf-8"),
        ("content-disposition", "inline; filename=\"athenemy.ics\""),
        ("cache-control", "private, max-age=900"),
    ]))
}

fn event(item: &CalendarItem) -> CalendarEvent {
    let (prefix, url) = match item.kind.as_str() {
        "live_session" => ("Live", item.url.clone()),
        "assessment_due" => ("Due", None),
        _ => ("Course due", None),
    };

    CalendarEvent {
        uid: format!("{}-{}@athenemy", item.kind, item.id),
        title: format!("{prefix}: {}", item.title),
        starts_at: item.starts_at,
        ends_at: item.ends_at,
        url,
        description: Some(item.course_title.clone()),
    }
}
