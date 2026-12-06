use laravel::console::{Console, command};
use serde_json::Value;

use crate::support::developer::openapi;

/// Print the `/api/v1` OpenAPI document (used to generate and drift-check the TypeScript SDK).
#[command("developer:openapi")]
async fn print_openapi(console: &mut Console) -> laravel::Result<()> {
    let mut document = openapi::document();
    document["servers"] = serde_json::json!([{ "url": "http://localhost:8000/api/v1" }]);
    console.line(serde_json::to_string_pretty(&sorted(document))?);
    Ok(())
}

/// Objects with sorted keys, so the output is stable across runs.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(key, value)| (key, sorted(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}
