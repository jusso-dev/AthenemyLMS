use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::learning;
use crate::http::handlers::learning::courses::enrollment_for;
use crate::models::{Certificate, Course, User};
use crate::support::certificate_pdf::{self, CertificateDocument};

#[derive(Serialize)]
struct CertificateView {
    number: String,
    recipient: String,
    course: String,
    issuer: String,
    issued_at: laravel::time::Timestamp,
    verify_url: String,
}

/// The learner's printable certificate, or what's still missing before it can be issued.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    enrollment_for(&user, &course).await?;

    let certificate = match current(&user, &course).await? {
        Some(certificate) => Some(view(&user, &course, certificate).await?),
        None => None,
    };
    let completion = learning::completion(user.id, course.id).await?;

    Ok(inertia::render(
        "learning/Certificate",
        props! {
            course => serde_json::json!({
                "title": course.title,
                "slug": course.slug,
                "certificates_enabled": course.certificates_enabled,
            }),
            certificate,
            completion,
        },
    ))
}

pub async fn download(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Download> {
    enrollment_for(&user, &course).await?;
    let certificate = current(&user, &course).await?.or_abort(404)?;
    let view = view(&user, &course, certificate).await?;

    let pdf = certificate_pdf::render(&CertificateDocument {
        number: &view.number,
        recipient: &view.recipient,
        course: &view.course,
        issuer: &view.issuer,
        issued_on: &view.issued_at.format("%B %-d, %Y").to_string(),
        verify_url: &view.verify_url,
    });

    Ok(Download::new(format!("{}.pdf", view.number), pdf).content_type("application/pdf"))
}

/// The learner's live certificate, issuing it now if they completed the course before
/// certificates existed for it.
async fn current(user: &User, course: &Course) -> laravel::Result<Option<Certificate>> {
    if !course.certificates_enabled {
        return Ok(None);
    }

    let certificate = match Certificate::find_for(user.id, course.id).await? {
        Some(certificate) => Some(certificate),
        None => learning::evaluate_completion(user, course).await?,
    };

    Ok(certificate.filter(|certificate| !certificate.is_revoked()))
}

async fn view(user: &User, course: &Course, certificate: Certificate) -> laravel::Result<CertificateView> {
    let instructor = User::find_or_fail(course.instructor_id).await?;
    let base = laravel::config().app.url.trim_end_matches('/').to_owned();

    Ok(CertificateView {
        verify_url: format!("{base}/certificates/{}", certificate.certificate_number),
        number: certificate.certificate_number,
        recipient: user.name.clone(),
        course: course.title.clone(),
        issuer: instructor.name,
        issued_at: certificate.issued_at,
    })
}
