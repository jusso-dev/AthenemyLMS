use std::collections::HashMap;

use laravel::http::Download;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::assessments::gradebook::{self, Learners, Weighting};
use crate::actions::{audit, organizations};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{Certificate, Course, Enrollment, OrganizationMembership, User};
use crate::support::progress;

/// Members × organisation courses: enrolment status, progress, completion, certificate and grade.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Download> {
    let organization = managed(&user, scope.organization, "records.export").await?;
    laravel::abort_unless(
        organizations::privacy_settings(organization.id)
            .await?
            .export_training_records_enabled,
        403,
    )?;

    let members = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(organization.id))
        .with(OrganizationMembership::user)
        .order_by(OrganizationMembership::id)
        .get()
        .await?;
    let courses = Course::query()
        .filter(Course::organization_id.eq(organization.id))
        .order_by(Course::title)
        .order_by(Course::id)
        .get()
        .await?;
    let course_ids: Vec<i64> = courses.iter().map(|course| course.id).collect();
    let enrollments: HashMap<(i64, i64), Enrollment> = Enrollment::query()
        .filter(Enrollment::course_id.is_in(course_ids.clone()))
        .get()
        .await?
        .into_iter()
        .map(|enrollment| ((enrollment.user_id, enrollment.course_id), enrollment))
        .collect();
    let certificates: HashMap<(i64, i64), Certificate> = Certificate::query()
        .filter(Certificate::course_id.is_in(course_ids))
        .filter(Certificate::revoked_at.is_null())
        .get()
        .await?
        .into_iter()
        .map(|certificate| ((certificate.user_id, certificate.course_id), certificate))
        .collect();
    let mut grades: HashMap<(i64, i64), i32> = HashMap::new();
    for course in &courses {
        for row in gradebook::for_course(course, Weighting::Equal, Learners::All)
            .await?
            .rows
        {
            if let Some(grade) = row.overall {
                grades.insert((row.user_id, course.id), grade);
            }
        }
    }

    let mut csv = String::from(
        "learner,email,role,course,status,progress_percent,completed_at,certificate_number,grade_percent\r\n",
    );
    for member in &members {
        let learner: &User = &member.user;
        for course in &courses {
            let key = (learner.id, course.id);
            let enrollment = enrollments.get(&key);
            let progress = match enrollment {
                Some(_) => progress::percent_complete(learner.id, course.id).await?.to_string(),
                None => String::new(),
            };
            let status = enrollment.map_or_else(
                || "not_enrolled".to_owned(),
                |enrollment| json!(enrollment.status).as_str().unwrap_or_default().to_owned(),
            );
            let row = [
                learner.name.clone(),
                learner.email.clone(),
                json!(member.role).as_str().unwrap_or_default().to_owned(),
                course.title.clone(),
                status,
                progress,
                enrollment
                    .and_then(|enrollment| enrollment.completed_at)
                    .map(|at| at.to_string())
                    .unwrap_or_default(),
                certificates
                    .get(&key)
                    .map(|certificate| certificate.certificate_number.clone())
                    .unwrap_or_default(),
                grades.get(&key).map(i32::to_string).unwrap_or_default(),
            ];
            csv.push_str(&row.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(","));
            csv.push_str("\r\n");
        }
    }

    audit::log(
        Some(organization.id),
        Some(user.id),
        "training_records.exported",
        "organization",
        organization.id,
        json!({ "members": members.len(), "courses": courses.len() }),
    )
    .await?;

    Ok(Download::new(
        format!("{}-training-records.csv", organization.slug),
        csv,
    ))
}

/// Quotes a CSV cell and neutralises spreadsheet formula prefixes...
fn csv_cell(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };

    format!("\"{}\"", value.replace('"', "\"\""))
}
