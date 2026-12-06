use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

/// An inclusive `from`–`to` day range from `YYYY-MM-DD` query values (UTC). Invalid values are
/// ignored so a bad bookmark shows everything rather than an error.
pub struct DateRange {
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub from_input: Option<String>,
    pub to_input: Option<String>,
}

impl DateRange {
    pub fn parse(from: Option<&str>, to: Option<&str>) -> Self {
        let from_date = from.and_then(parse_date);
        let to_date = to.and_then(parse_date);

        Self {
            from: from_date.and_then(start_of),
            to: to_date
                .and_then(|date| date.checked_add(1.day()).ok())
                .and_then(start_of),
            from_input: from_date.map(|date| date.to_string()),
            to_input: to_date.map(|date| date.to_string()),
        }
    }
}

fn parse_date(value: &str) -> Option<Date> {
    value.trim().parse::<Date>().ok()
}

fn start_of(date: Date) -> Option<Timestamp> {
    date.at(0, 0, 0, 0).in_tz("UTC").ok().map(|zoned| zoned.timestamp())
}
