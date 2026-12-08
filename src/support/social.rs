use laravel::time::{Dates, Timestamp, ToSpan};
use pulldown_cmark::{Options, Parser, html};

/// Renders learner-written Markdown to HTML with only a safe allow-list of tags and attributes.
pub fn markdown(source: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_TASKLISTS);

    let mut rendered = String::new();
    html::push_html(&mut rendered, Parser::new_ext(source, options));

    ammonia::Builder::default()
        .url_schemes(["http", "https", "mailto"].into())
        .link_rel(Some("noopener noreferrer nofollow ugc"))
        .clean(&rendered)
        .to_string()
}

/// A calendar entry rendered as an RFC 5545 `VEVENT`.
pub struct CalendarEvent {
    pub uid: String,
    pub title: String,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub url: Option<String>,
    pub description: Option<String>,
}

pub fn ics(name: &str, events: &[CalendarEvent]) -> String {
    let stamp = format_time(laravel::now().timestamp());
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Athenemy//LMS//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        format!("X-WR-CALNAME:{}", escape(name)),
    ];

    for event in events {
        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:{}", escape(&event.uid)));
        lines.push(format!("DTSTAMP:{stamp}"));
        lines.push(format!("DTSTART:{}", format_time(event.starts_at)));
        lines.push(format!("DTEND:{}", format_time(event.ends_at)));
        lines.push(format!("SUMMARY:{}", escape(&event.title)));
        if let Some(url) = &event.url {
            lines.push(format!("URL:{}", escape(url)));
        }
        if let Some(description) = &event.description {
            lines.push(format!("DESCRIPTION:{}", escape(description)));
        }
        lines.push("END:VEVENT".into());
    }

    lines.push("END:VCALENDAR".into());
    lines.iter().map(|line| fold(line)).collect::<Vec<_>>().join("\r\n") + "\r\n"
}

pub fn end_of(starts_at: Timestamp, minutes: i32) -> Timestamp {
    starts_at.plus((minutes.max(0) as i64).minutes())
}

fn format_time(timestamp: Timestamp) -> String {
    timestamp.strftime("%Y%m%dT%H%M%SZ").to_string()
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\n', '\r'], "\\n")
}

/// Folds content lines at 75 octets as RFC 5545 requires, without splitting a UTF-8 character.
fn fold(line: &str) -> String {
    let mut folded = String::with_capacity(line.len() + line.len() / 74 * 3);
    let mut width = 0;

    for character in line.chars() {
        let size = character.len_utf8();
        if width + size > 75 {
            folded.push_str("\r\n ");
            width = 1;
        }
        folded.push(character);
        width += size;
    }

    folded
}
