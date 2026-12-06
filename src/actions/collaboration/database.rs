//! Database activity: teacher-defined fields, learner entries with approval, comments, ratings,
//! search and CSV export/import. Templates are a field order, never raw HTML.

use std::collections::HashMap;

use laravel::model::{create, update};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::record_event;
use crate::models::{CollaborativeActivity, Course, DatabaseEntry, DatabaseField, User};

pub const FIELD_KINDS: &[&str] = &[
    "text", "textarea", "number", "date", "menu", "checkbox", "url", "file", "image",
];
pub const MAX_IMPORT_ROWS: usize = 2000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub approval_required: bool,
    pub allow_comments: bool,
    pub allow_ratings: bool,
    /// Field ids shown in the list view, in order (all fields when empty).
    pub list_fields: Vec<i64>,
    /// Field ids shown on a single entry, in order (all fields when empty).
    pub single_fields: Vec<i64>,
    pub max_entries: Option<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            approval_required: false,
            allow_comments: true,
            allow_ratings: false,
            list_fields: Vec::new(),
            single_fields: Vec::new(),
            max_entries: None,
        }
    }
}

pub async fn fields(activity_id: i64) -> laravel::Result<Vec<DatabaseField>> {
    DatabaseField::query()
        .filter(DatabaseField::activity_id.eq(activity_id))
        .order_by(DatabaseField::position)
        .order_by(DatabaseField::id)
        .get()
        .await
}

/// The fields of a template in its configured order, falling back to every field.
pub fn ordered<'a>(fields: &'a [DatabaseField], order: &[i64]) -> Vec<&'a DatabaseField> {
    if order.is_empty() {
        return fields.iter().collect();
    }
    order
        .iter()
        .filter_map(|id| fields.iter().find(|field| field.id == *id))
        .collect()
}

/// Validates one value for a field. Files and images are stored separately and arrive here as
/// their stored path.
pub fn clean_value(field: &DatabaseField, raw: &str) -> Result<Value, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return if field.required && field.kind != "checkbox" {
            Err(format!("{} is required.", field.name))
        } else {
            Ok(Value::Null)
        };
    }
    match field.kind.as_str() {
        "number" => raw
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(|n| json!(n))
            .ok_or_else(|| format!("{} must be a number.", field.name)),
        "date" => raw
            .parse::<laravel::time::civil::Date>()
            .map(|date| json!(date.to_string()))
            .map_err(|_| format!("{} must be a date (YYYY-MM-DD).", field.name)),
        "menu" => {
            if field.option_list().iter().any(|option| option == raw) {
                Ok(json!(raw))
            } else {
                Err(format!("Choose one of the options for {}.", field.name))
            }
        }
        "checkbox" => Ok(json!(matches!(raw, "1" | "true" | "on" | "yes"))),
        "url" => {
            if (raw.starts_with("https://") || raw.starts_with("http://"))
                && url::Url::parse(raw).is_ok()
                && raw.len() <= 2048
            {
                Ok(json!(raw))
            } else {
                Err(format!("{} must be a web address starting with https://.", field.name))
            }
        }
        "textarea" => Ok(json!(raw.chars().take(20_000).collect::<String>())),
        "file" | "image" => Ok(json!(raw)),
        _ => Ok(json!(raw.chars().take(1000).collect::<String>())),
    }
}

/// Validates every field's raw value into an entry's content.
pub fn clean_content(fields: &[DatabaseField], raw: &HashMap<String, String>) -> Result<Value, (String, String)> {
    let mut content = Map::new();
    for field in fields {
        if matches!(field.kind.as_str(), "file" | "image") {
            continue;
        }
        let value = raw.get(&field.id.to_string()).map(String::as_str).unwrap_or_default();
        let cleaned = clean_value(field, value).map_err(|message| (format!("fields.{}", field.id), message))?;
        content.insert(field.id.to_string(), cleaned);
    }
    Ok(Value::Object(content))
}

pub async fn add_entry(
    course: &Course,
    activity: &CollaborativeActivity,
    user: &User,
    manages: bool,
    content: Value,
) -> laravel::Result<DatabaseEntry> {
    let settings: Settings = activity.config();
    let approved = manages || !settings.approval_required;
    let entry = create!(DatabaseEntry {
        activity_id: activity.id,
        user_id: user.id,
        approved,
        content,
    })
    .await?;
    record_event(
        "database.entry_added",
        course,
        activity,
        Some(user.id),
        json!({ "entry": { "id": entry.id, "approved": approved } }),
        format!("{}", entry.id),
    )
    .await?;
    if approved {
        super::progress_changed(user.id, course).await?;
    }
    Ok(entry)
}

pub async fn set_approved(
    course: &Course,
    activity: &CollaborativeActivity,
    mut entry: DatabaseEntry,
    approved: bool,
) -> laravel::Result<()> {
    update!(entry { approved }).await?;
    refresh_grade(activity, entry.user_id).await?;
    super::progress_changed(entry.user_id, course).await
}

pub async fn refresh_grade(activity: &CollaborativeActivity, author_id: i64) -> laravel::Result<()> {
    let settings: Settings = activity.config();
    if !settings.allow_ratings {
        return Ok(());
    }
    let grade = super::ratings::author_grade(activity, "database_entry", author_id).await?;
    super::record_grade(activity.assessment_id, author_id, grade).await
}

/// Entries the viewer may read: approved ones, their own, and everything for staff.
pub async fn visible_entries(activity_id: i64, viewer_id: i64, manages: bool) -> laravel::Result<Vec<DatabaseEntry>> {
    let mut query = DatabaseEntry::query().filter(DatabaseEntry::activity_id.eq(activity_id));
    if !manages {
        query = query.filter(DatabaseEntry::approved.eq(true) | DatabaseEntry::user_id.eq(viewer_id));
    }
    query.order_by(DatabaseEntry::id.desc()).get().await
}

/// Plain-text rendering of a value, for search, lists and CSV.
pub fn display(field: &DatabaseField, value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(checked)) => if *checked { "Yes" } else { "No" }.to_owned(),
        Some(Value::String(text)) if matches!(field.kind.as_str(), "file" | "image") => {
            text.rsplit('/').next().unwrap_or_default().to_owned()
        }
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

pub fn matches(fields: &[DatabaseField], entry: &DatabaseEntry, needle: &str) -> bool {
    let needle = needle.to_lowercase();
    fields.iter().any(|field| {
        display(field, entry.content.get(field.id.to_string()))
            .to_lowercase()
            .contains(&needle)
    })
}

pub fn csv_rows(fields: &[DatabaseField], entries: &[DatabaseEntry], names: &HashMap<i64, String>) -> Vec<Vec<String>> {
    let mut header = vec![
        "Entry".to_owned(),
        "Author".to_owned(),
        "Approved".to_owned(),
        "Added".to_owned(),
    ];
    header.extend(fields.iter().map(|field| field.name.clone()));
    let mut rows = vec![header];
    for entry in entries {
        let mut row = vec![
            entry.id.to_string(),
            names.get(&entry.user_id).cloned().unwrap_or_default(),
            if entry.approved { "yes" } else { "no" }.to_owned(),
            entry.created_at.strftime("%Y-%m-%d").to_string(),
        ];
        row.extend(
            fields
                .iter()
                .map(|field| display(field, entry.content.get(field.id.to_string()))),
        );
        rows.push(row);
    }
    rows
}

/// Parses an import CSV whose header row names fields. Unknown columns are ignored; file and image
/// fields can't be imported. Returns cleaned contents, or the first problem found.
pub fn parse_csv(fields: &[DatabaseField], csv: &str) -> Result<Vec<Value>, String> {
    let mut reader = csv::ReaderBuilder::new().flexible(true).from_reader(csv.as_bytes());
    let headers = reader
        .headers()
        .map_err(|_| "The CSV has no header row.".to_string())?
        .clone();
    let columns: Vec<Option<&DatabaseField>> = headers
        .iter()
        .map(|name| {
            fields.iter().find(|field| {
                field.name.eq_ignore_ascii_case(name.trim()) && !matches!(field.kind.as_str(), "file" | "image")
            })
        })
        .collect();
    if columns.iter().all(Option::is_none) {
        return Err("No CSV column matches a field name.".into());
    }

    let mut contents = Vec::new();
    for (line, record) in reader.records().enumerate() {
        let record = record.map_err(|_| format!("Row {} couldn't be read.", line + 2))?;
        let mut raw = HashMap::new();
        for (index, value) in record.iter().enumerate() {
            if let Some(Some(field)) = columns.get(index) {
                raw.insert(field.id.to_string(), value.to_owned());
            }
        }
        let content = clean_content(fields, &raw).map_err(|(_, message)| format!("Row {}: {message}", line + 2))?;
        contents.push(content);
        if contents.len() > MAX_IMPORT_ROWS {
            return Err(format!("Import at most {MAX_IMPORT_ROWS} rows at a time."));
        }
    }
    Ok(contents)
}

pub fn to_csv(rows: &[Vec<String>]) -> String {
    let mut writer = csv::Writer::from_writer(Vec::new());
    for row in rows {
        let safe: Vec<String> = row.iter().map(|cell| neutralise(cell)).collect();
        let _ = writer.write_record(&safe);
    }
    String::from_utf8(writer.into_inner().unwrap_or_default()).unwrap_or_default()
}

/// Prefixes cells that spreadsheets would run as formulas.
pub fn neutralise(cell: &str) -> String {
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_owned()
    }
}
