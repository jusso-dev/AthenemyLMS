use laravel::db;
use laravel::mail;
use laravel::model::update;

use crate::actions::commerce::checkout;
use crate::mail::enrollments::EnrollmentConfirmation;
use crate::models::{AutomationRule, Course, Enrollment, Organization, Payment, PaymentStatus, User};

/// Methods whose confirmation is sent once for the whole purchase rather than per enrolment.
const PURCHASE_METHODS: [&str; 2] = ["payment", "subscription"];

/// Built-in "you're enrolled" email for a new enrolment. One source per organisation: when the
/// organisation runs its own `enrollment.created` email automation, or has turned the built-in
/// email off, nothing is sent here. `confirmation_sent_at` makes it once-only.
pub async fn send_for_enrollment(user: &User, course: &Course, enrollment: &Enrollment) -> laravel::Result<()> {
    if PURCHASE_METHODS.contains(&enrollment.method.as_str()) || !builtin_enabled(course.organization_id).await? {
        return Ok(());
    }
    if claim(&[enrollment.id]).await?.is_empty() {
        return Ok(());
    }

    mail::to(user)
        .queue(EnrollmentConfirmation::new(user, std::slice::from_ref(course), None))
        .await?;

    Ok(())
}

/// One confirmation per paid purchase listing every course it unlocked; claimed through
/// `payments.enrollment_email_sent_at` so webhook replays never resend.
pub async fn send_for_payment(payment_id: i64) -> laravel::Result<()> {
    let payment = Payment::find_or_fail(payment_id).await?;
    if payment.subscription_id.is_some() {
        return Ok(());
    }
    let courses = checkout::payment_courses(&payment).await?;
    if !builtin_enabled(courses.first().and_then(|course| course.organization_id)).await? {
        return Ok(());
    }

    let claimed = update!(Payment::query().filter(
        Payment::id.eq(payment_id)
            & Payment::enrollment_email_sent_at.is_null()
            & Payment::status.is_in([PaymentStatus::Paid, PaymentStatus::PartiallyRefunded])
    ) {
        enrollment_email_sent_at: Some(laravel::now().timestamp()),
    })
    .await?;
    if claimed == 0 {
        return Ok(());
    }

    let user = User::find_or_fail(payment.user_id).await?;
    send_claimed(&user, &courses, Some(&payment)).await
}

/// Confirms courses newly unlocked by a subscription.
pub async fn send_for_courses(user: &User, courses: &[Course]) -> laravel::Result<()> {
    if courses.is_empty() || !builtin_enabled(courses[0].organization_id).await? {
        return Ok(());
    }

    send_claimed(user, courses, None).await
}

/// Whether the built-in confirmation is the organisation's source of enrolment emails.
pub async fn builtin_enabled(organization_id: Option<i64>) -> laravel::Result<bool> {
    let Some(organization_id) = organization_id else {
        return Ok(true);
    };
    let enabled = Organization::find(organization_id)
        .await?
        .is_none_or(|organization| organization.enrollment_emails_enabled);

    Ok(enabled && !automation_sends_welcome(organization_id).await?)
}

pub async fn automation_sends_welcome(organization_id: i64) -> laravel::Result<bool> {
    AutomationRule::query()
        .filter(AutomationRule::organization_id.eq(organization_id))
        .filter(AutomationRule::enabled.eq(true))
        .filter(AutomationRule::event_type.eq("enrollment.created"))
        .filter(AutomationRule::action_type.eq("send_email"))
        .exists()
        .await
}

async fn send_claimed(user: &User, courses: &[Course], payment: Option<&Payment>) -> laravel::Result<()> {
    let enrollment_ids = Enrollment::query()
        .filter(Enrollment::user_id.eq(user.id))
        .filter(Enrollment::course_id.is_in(courses.iter().map(|course| course.id).collect::<Vec<_>>()))
        .pluck(Enrollment::id)
        .await?;
    let claimed = claim(&enrollment_ids).await?;
    let courses: Vec<Course> = match payment {
        Some(_) => courses.to_vec(),
        None => courses
            .iter()
            .filter(|course| claimed.contains(&course.id))
            .cloned()
            .collect(),
    };
    if courses.is_empty() {
        return Ok(());
    }

    mail::to(user)
        .queue(EnrollmentConfirmation::new(user, &courses, payment))
        .await?;

    Ok(())
}

/// Marks enrolments confirmed, returning the course ids of the ones this call claimed.
async fn claim(enrollment_ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if enrollment_ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids = enrollment_ids.to_vec();
    let now = laravel::now().timestamp();

    db::query!(
        "UPDATE enrollments SET confirmation_sent_at = {now}
         WHERE id IN ({...ids}) AND confirmation_sent_at IS NULL
         RETURNING course_id"
    )
    .select_as::<i64>()
    .await
}
