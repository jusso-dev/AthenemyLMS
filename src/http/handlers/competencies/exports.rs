use laravel::http::Download;
use laravel::prelude::*;

use super::authorize_framework;
use crate::actions::competencies;
use crate::models::{CompetencyFramework, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    framework: CompetencyFramework,
) -> laravel::Result<Download> {
    authorize_framework(&user, &framework).await?;
    let csv = competencies::export_csv(&framework).await?;
    let name: String = framework
        .id_number
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();

    Ok(Download::new(format!("competency-framework-{name}.csv"), csv).content_type("text/csv; charset=utf-8"))
}
