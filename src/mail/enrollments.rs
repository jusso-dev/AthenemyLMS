use laravel::mail::Mailable;
use serde::Serialize;

use crate::models::{Course, Payment, User};

#[derive(Serialize)]
pub struct EnrolledCourse {
    pub title: String,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "You're enrolled in {headline}", view = "mail.enrollment-confirmation")]
pub struct EnrollmentConfirmation {
    pub name: String,
    pub headline: String,
    pub courses: Vec<EnrolledCourse>,
    pub payment_id: Option<i64>,
    pub dashboard_url: String,
}

impl EnrollmentConfirmation {
    pub fn new(user: &User, courses: &[Course], payment: Option<&Payment>) -> Self {
        let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();
        let headline = match courses {
            [only] => only.title.clone(),
            many => format!("{} courses", many.len()),
        };

        Self {
            name: user.name.clone(),
            headline,
            courses: courses
                .iter()
                .map(|course| EnrolledCourse {
                    title: course.title.clone(),
                    url: format!("{app_url}/learn/{}", course.slug),
                })
                .collect(),
            payment_id: payment.map(|payment| payment.id),
            dashboard_url: format!("{app_url}/dashboard/my-courses"),
        }
    }
}
