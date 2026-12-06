use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Certificate, Course, OrganizationPrivacySettings, User};

#[laravel::query]
#[derive(Serialize)]
pub struct Lookup {
    #[transform(uppercase)]
    #[validate(max_length(64))]
    number: Option<String>,
}

/// The verification form; a submitted number redirects to its public record.
pub async fn index(Query(lookup): Query<Lookup>) -> Response {
    match lookup
        .number
        .as_deref()
        .map(str::trim)
        .filter(|number| !number.is_empty())
    {
        Some(number) => Redirect::to(format!("/certificates/{}", urlencode(number))).into_response(),
        None => inertia::render("catalog/certificates/Verify", props! {}).into_response(),
    }
}

#[derive(Serialize)]
struct VerifiedCertificate {
    number: String,
    status: &'static str,
    learner: Option<String>,
    course: Option<String>,
    issuer: Option<String>,
    issued_at: Option<laravel::time::Timestamp>,
    revoked_at: Option<laravel::time::Timestamp>,
}

pub async fn show(Params(number): Params<String>) -> laravel::Result<Page> {
    let number = number.trim().to_uppercase();
    let certificate = Certificate::query()
        .filter(Certificate::certificate_number.eq(number.as_str()))
        .with((Certificate::user, Certificate::course.with(Course::instructor)))
        .first()
        .await?;

    let record = match certificate {
        Some(certificate) if is_public(&certificate.course).await? => verified(certificate),
        _ => VerifiedCertificate {
            number,
            status: "not_found",
            learner: None,
            course: None,
            issuer: None,
            issued_at: None,
            revoked_at: None,
        },
    };

    Ok(inertia::render(
        "catalog/certificates/Show",
        props! { certificate => record },
    ))
}

fn verified(certificate: Certificate) -> VerifiedCertificate {
    let user: &User = &certificate.user;
    let course: &Course = &certificate.course;

    VerifiedCertificate {
        status: if certificate.is_revoked() { "revoked" } else { "valid" },
        learner: Some(display_name(&user.name)),
        course: Some(course.title.clone()),
        issuer: Some(course.instructor.name.clone()),
        issued_at: Some(certificate.issued_at),
        revoked_at: certificate.revoked_at,
        number: certificate.certificate_number,
    }
}

async fn is_public(course: &Course) -> laravel::Result<bool> {
    let Some(organization_id) = course.organization_id else {
        return Ok(true);
    };

    Ok(OrganizationPrivacySettings::query()
        .filter(OrganizationPrivacySettings::organization_id.eq(organization_id))
        .first()
        .await?
        .is_none_or(|settings| settings.allow_public_certificates))
}

/// "Sam Student" → "Sam S." so a public lookup never reveals a learner's full name.
pub fn display_name(name: &str) -> String {
    let mut parts = name.split_whitespace();
    let first = parts.next().unwrap_or("Learner");

    match parts.last().and_then(|last| last.chars().next()) {
        Some(initial) => format!("{first} {}.", initial.to_uppercase()),
        None => first.to_owned(),
    }
}

fn urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::display_name;

    #[test]
    fn public_names_show_only_a_last_initial() {
        assert_eq!(display_name("Sam Student"), "Sam S.");
        assert_eq!(display_name("Ada Augusta King lovelace"), "Ada L.");
        assert_eq!(display_name("Prince"), "Prince");
        assert_eq!(display_name("  "), "Learner");
    }
}
