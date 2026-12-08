use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::models::{Certificate, Course, Enrollment, EnrollmentStatus, Lesson, LessonProgress, User};
use crate::support::progress;

#[derive(Clone, Debug, Serialize, db::FromRow)]
pub struct PendingItem {
    pub id: i64,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Completion {
    #[serde(skip)]
    pub has_requirements: bool,
    pub total_lessons: i64,
    pub completed_lessons: i64,
    pub missing_assessments: Vec<PendingItem>,
    pub missing_packages: Vec<PendingItem>,
}

impl Completion {
    pub fn is_complete(&self) -> bool {
        self.has_requirements
            && self.completed_lessons >= self.total_lessons
            && self.missing_assessments.is_empty()
            && self.missing_packages.is_empty()
    }

    pub fn percent(&self) -> u8 {
        if self.total_lessons == 0 {
            return 0;
        }

        ((self.completed_lessons * 100) / self.total_lessons).min(100) as u8
    }
}

/// What a learner still has to do: visible lessons, required assessments without a passing
/// submission, and ready SCORM packages attached to the course without a completed attempt.
pub async fn completion(user_id: i64, course_id: i64) -> laravel::Result<Completion> {
    let (total_lessons, completed_lessons) = progress::lesson_counts(user_id, course_id).await?;
    let since = Enrollment::find_for(user_id, course_id)
        .await?
        .and_then(|enrollment| enrollment.progress_reset_at)
        .unwrap_or(laravel::time::Timestamp::UNIX_EPOCH);

    let missing_assessments = db::query!(
        "SELECT a.id, a.title FROM assessments a
         WHERE a.course_id = {course_id} AND a.required_for_completion
           AND NOT EXISTS (
               SELECT 1 FROM assessment_submissions s
               WHERE s.assessment_id = a.id AND s.user_id = {user_id} AND s.passed AND NOT s.is_preview
                 AND s.created_at >= {since}
           )
         ORDER BY a.position, a.id"
    )
    .select_as::<PendingItem>()
    .await?;

    let required_items = db::query!(
        "SELECT
            (SELECT COUNT(*) FROM assessments WHERE course_id = {course_id} AND required_for_completion)
          + (SELECT COUNT(*) FROM external_packages
             WHERE course_id = {course_id} AND lesson_id IS NOT NULL AND status = 'ready')"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let missing_packages = db::query!(
        "SELECT p.id, p.title FROM external_packages p
         WHERE p.course_id = {course_id} AND p.lesson_id IS NOT NULL AND p.status = 'ready'
           AND NOT EXISTS (
               SELECT 1 FROM external_package_attempts t
               WHERE t.external_package_id = p.id AND t.user_id = {user_id}
                 AND t.completion_status IN ('completed', 'passed') AND t.updated_at >= {since}
           )
         ORDER BY p.id"
    )
    .select_as::<PendingItem>()
    .await?;

    Ok(Completion {
        has_requirements: total_lessons > 0 || required_items > 0,
        total_lessons,
        completed_lessons,
        missing_assessments,
        missing_packages,
    })
}

/// Marks a lesson complete for the learner, then re-evaluates course completion.
pub async fn complete_lesson(user: &User, course: &Course, lesson: &Lesson) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let (user_id, lesson_id) = (user.id, lesson.id);

    let newly_completed = db::query!(
        "INSERT INTO lesson_progress (user_id, lesson_id, completed_at, last_seen_at)
         VALUES ({user_id}, {lesson_id}, {now}, {now})
         ON CONFLICT (user_id, lesson_id) DO UPDATE
           SET completed_at = {now}, last_seen_at = {now}
           WHERE lesson_progress.completed_at IS NULL"
    )
    .update()
    .await?
        > 0;

    if newly_completed {
        events::record(NewEvent {
            kind: "lesson.completed",
            organization_id: course.organization_id,
            user_id: Some(user.id),
            course_id: Some(course.id),
            payload: json!({
                "user": { "id": user.id, "name": user.name, "email": user.email },
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
                "lesson": { "id": lesson.id, "title": lesson.title },
            }),
            idempotency_key: Some(format!("lesson.completed:{}:{}", user.id, lesson.id)),
        })
        .await?;
    }

    evaluate_completion(user, course).await?;

    Ok(())
}

/// Records that the learner opened a lesson (and the course) without changing completion.
pub async fn record_visit(user: &User, course: &Course, lesson: &Lesson) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let (user_id, lesson_id, course_id) = (user.id, lesson.id, course.id);

    db::query!(
        "INSERT INTO lesson_progress (user_id, lesson_id, last_seen_at)
         VALUES ({user_id}, {lesson_id}, {now})
         ON CONFLICT (user_id, lesson_id) DO UPDATE SET last_seen_at = {now}"
    )
    .update()
    .await?;

    update!(Enrollment::query().filter(Enrollment::user_id.eq(user_id) & Enrollment::course_id.eq(course_id)) {
        last_accessed_at: now,
    })
    .await?;

    Ok(())
}

/// Completes the learner's enrolment once every requirement is met, recording `course.completed`
/// and issuing a certificate when the course offers one. Completion is sticky, like Moodle: later
/// curriculum changes never revoke a completion or certificate. Safe to call repeatedly, and meant
/// to be called by other slices (assessments, SCORM) after progress changes.
pub async fn evaluate_completion(user: &User, course: &Course) -> laravel::Result<Option<Certificate>> {
    let Some(mut enrollment) = Enrollment::find_for(user.id, course.id).await? else {
        return Ok(None);
    };
    if !enrollment.status.grants_access() {
        return Ok(None);
    }

    crate::actions::activities::completion::sync(user, course).await?;

    if enrollment.status == EnrollmentStatus::Active {
        if !meets_criteria(user.id, course).await? {
            return Ok(None);
        }

        update!(enrollment {
            status: EnrollmentStatus::Completed,
            completed_at: laravel::now(),
        })
        .await?;

        events::record(NewEvent {
            kind: "course.completed",
            organization_id: course.organization_id,
            user_id: Some(user.id),
            course_id: Some(course.id),
            payload: json!({
                "enrollment_id": enrollment.id,
                "user": { "id": user.id, "name": user.name, "email": user.email },
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
            }),
            idempotency_key: Some(match enrollment.progress_reset_at {
                Some(reset_at) => format!("course.completed:{}:{}", enrollment.id, reset_at.as_second()),
                None => format!("course.completed:{}", enrollment.id),
            }),
        })
        .await?;
    }

    if !course.certificates_enabled {
        return Ok(None);
    }

    issue_certificate(user, course).await.map(Some)
}

/// Whether the learner meets the course's completion criteria: the teacher's saved criteria, or
/// by default every lesson, required assessment and lesson-attached SCORM package.
pub async fn meets_criteria(user_id: i64, course: &Course) -> laravel::Result<bool> {
    match crate::actions::activities::criteria::standing(course, user_id).await? {
        Some(standing) => Ok(standing.complete),
        None => Ok(completion(user_id, course.id).await?.is_complete()),
    }
}

/// Issues (or returns the existing) certificate for a completed course.
pub async fn issue_certificate(user: &User, course: &Course) -> laravel::Result<Certificate> {
    if let Some(existing) = Certificate::find_for(user.id, course.id).await? {
        return reissue_after_reset(user, course, existing).await;
    }

    let (user_id, course_id) = (user.id, course.id);
    let number = Certificate::generate_number();
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO certificates (certificate_number, user_id, course_id, issued_at)
         VALUES ({number}, {user_id}, {course_id}, {now})
         ON CONFLICT (user_id, course_id) DO NOTHING"
    )
    .insert()
    .await?;

    let certificate = Certificate::find_for(user.id, course.id).await?.or_abort(500)?;

    events::record(NewEvent {
        kind: "certificate.issued",
        organization_id: course.organization_id,
        user_id: Some(user.id),
        course_id: Some(course.id),
        payload: json!({
            "certificate_number": certificate.certificate_number,
            "user": { "id": user.id, "name": user.name, "email": user.email },
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
        }),
        idempotency_key: Some(format!("certificate.issued:{}", certificate.id)),
    })
    .await?;

    Ok(certificate)
}

/// A certificate revoked by a progress reset is reissued under a new number once the learner
/// completes again; certificates revoked for any other reason stay revoked.
async fn reissue_after_reset(
    user: &User,
    course: &Course,
    mut certificate: Certificate,
) -> laravel::Result<Certificate> {
    let Some(revoked_at) = certificate.revoked_at else {
        return Ok(certificate);
    };
    let reset_at = Enrollment::find_for(user.id, course.id)
        .await?
        .and_then(|enrollment| enrollment.progress_reset_at);
    if reset_at.is_none_or(|reset_at| revoked_at > reset_at) {
        return Ok(certificate);
    }

    update!(certificate {
        certificate_number: Certificate::generate_number(),
        issued_at: laravel::now(),
        revoked_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    events::record(NewEvent {
        kind: "certificate.issued",
        organization_id: course.organization_id,
        user_id: Some(user.id),
        course_id: Some(course.id),
        payload: json!({
            "certificate_number": certificate.certificate_number,
            "user": { "id": user.id, "name": user.name, "email": user.email },
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
            "reissued": true,
        }),
        idempotency_key: Some(format!(
            "certificate.issued:{}:{}",
            certificate.id, certificate.certificate_number
        )),
    })
    .await?;

    Ok(certificate)
}

impl Certificate {
    pub async fn find_for(user_id: i64, course_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(user_id) & Self::course_id.eq(course_id))
            .first()
            .await
    }

    /// `ATH-YYYY-XXXXXXXX` with an unambiguous uppercase alphabet (no 0/O, 1/I/L).
    pub fn generate_number() -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

        let token: String = laravel::str::random(32)
            .bytes()
            .map(|byte| ALPHABET[usize::from(byte) % ALPHABET.len()] as char)
            .take(10)
            .collect();

        format!("ATH-{}-{token}", laravel::now().year())
    }

    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }
}

impl LessonProgress {
    pub async fn completed_lesson_ids(user_id: i64, course_id: i64) -> laravel::Result<Vec<i64>> {
        db::query!(
            "SELECT lp.lesson_id FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE lp.user_id = {user_id} AND s.course_id = {course_id} AND lp.completed_at IS NOT NULL"
        )
        .select_as::<i64>()
        .await
    }
}

/// Lets a learner re-take a course: clears lesson progress, un-completes the enrolment, revokes
/// the certificate, and records `progress_reset_at` so earlier assessment passes and SCORM
/// completions no longer count. Submissions are kept as history.
pub async fn reset_progress(actor: &User, enrollment: &Enrollment, course: &Course) -> laravel::Result<()> {
    let (user_id, course_id) = (enrollment.user_id, course.id);
    let now = laravel::now().timestamp();

    let revoked = db::transaction(async |_| {
        let mut enrollment = Enrollment::query()
            .filter(Enrollment::id.eq(enrollment.id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        db::query!(
            "DELETE FROM lesson_progress
             WHERE user_id = {user_id}
               AND lesson_id IN (SELECT l.id FROM lessons l
                                 JOIN course_sections s ON s.id = l.section_id
                                 WHERE s.course_id = {course_id})"
        )
        .update()
        .await?;

        let status = if enrollment.status == EnrollmentStatus::Completed {
            EnrollmentStatus::Active
        } else {
            enrollment.status
        };
        update!(enrollment {
            status,
            completed_at: None::<laravel::time::Timestamp>,
            progress_reset_at: now,
        })
        .await?;

        update!(Certificate::query().filter(
            Certificate::user_id.eq(user_id) & Certificate::course_id.eq(course_id) & Certificate::revoked_at.is_null()
        ) {
            revoked_at: Some(now),
        })
        .await
    })
    .await?;

    crate::actions::audit::log(
        course.organization_id,
        Some(actor.id),
        "enrollment.progress_reset",
        "enrollment",
        enrollment.id,
        json!({ "course_id": course_id, "user_id": user_id, "certificate_revoked": revoked > 0 }),
    )
    .await
}
