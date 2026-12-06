//! Moodle's collaborative activities — workshop, glossary, wiki, choice, feedback, database and
//! H5P — registered as outline activity kinds. Every kind keeps its record in
//! `collaborative_activities`; graded kinds own hidden `Assessment` rows so their grades land in the
//! regular gradebook.

pub mod choice;
pub mod database;
pub mod feedback;
pub mod glossary;
pub mod h5p;
mod kinds;
pub mod ratings;
pub mod wiki;
pub mod workshop;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

pub use self::kinds::{
    ChoiceActivity, DatabaseActivity, FeedbackActivity, GlossaryActivity, H5pActivity, WikiActivity, WorkshopActivity,
};
use crate::actions::activities::outline::{self, Gate};
use crate::actions::assessments;
use crate::actions::events::{self, NewEvent};
use crate::actions::groups::{self, GroupMode};
use crate::models::{
    Assessment, AssessmentSubmission, AssessmentType, CollaborativeActivity, Course, CoursePolicy, CourseSection,
    Enrollment, SubmissionStatus, User,
};

pub const KINDS: &[&str] = &["workshop", "glossary", "wiki", "choice", "feedback", "database", "h5p"];

/// URL path segment for each kind (`/learn/{course}/{segment}/{id}`).
pub fn segment(kind: &str) -> &'static str {
    match kind {
        "workshop" => "workshops",
        "glossary" => "glossaries",
        "wiki" => "wikis",
        "choice" => "choices",
        "feedback" => "feedback",
        "database" => "databases",
        _ => "h5p",
    }
}

pub fn learner_url(course: &Course, activity: &CollaborativeActivity) -> String {
    format!("/learn/{}/{}/{}", course.slug, segment(&activity.kind), activity.id)
}

pub fn teacher_url(course: &Course, activity: &CollaborativeActivity) -> String {
    format!("/dashboard/courses/{}/collaboration/{}", course.slug, activity.id)
}

/// Who is opening a collaborative activity and what they may do there.
pub struct Viewer {
    pub user: User,
    pub manages: bool,
    pub enrolled: bool,
    pub gate: Gate,
    /// Groups this viewer may see under the activity's group mode; `None` means everyone.
    pub visible_groups: Option<Vec<i64>>,
    pub mode: GroupMode,
    pub own_groups: Vec<i64>,
}

impl Viewer {
    pub fn id(&self) -> i64 {
        self.user.id
    }

    /// Whether this viewer may see work by a learner in `their_groups`.
    pub fn sees_member(&self, their_groups: &[i64]) -> bool {
        match &self.visible_groups {
            None => true,
            Some(mine) => their_groups.iter().any(|group| mine.contains(group)),
        }
    }
}

/// Checks a route-bound activity is of `kind` in this course, the viewer is enrolled or course
/// staff, and restrict access lets them in (staff bypass it). With `record_view`, notes the visit.
pub async fn open(
    user: User,
    course: &Course,
    kind: &str,
    activity: CollaborativeActivity,
    record_view: bool,
) -> laravel::Result<(CollaborativeActivity, Viewer)> {
    laravel::abort_unless(activity.course_id == course.id && activity.kind == kind, 404)?;
    let manages = user.can(CoursePolicy::manage, course).await?;
    let enrolled = Enrollment::has_access(user.id, course.id).await?;
    laravel::abort_unless(manages || enrolled, 404)?;

    let gate = outline::authorize(&user, course, kind, Some(activity.id)).await?;
    laravel::abort_unless(gate.module.is_some(), 404)?;
    if record_view && enrolled {
        outline::visited(&user, course, &gate).await?;
    }

    let mode = groups::effective_mode(course, gate.module.as_ref());
    let visible_groups = if manages && (mode != GroupMode::Separate || groups::sees_all_groups(&user, course).await?) {
        None
    } else {
        groups::visible_groups(&user, course, mode).await?
    };
    let own_groups = groups::Directory::load(course.id).await?.groups_of(user.id);

    Ok((
        activity,
        Viewer {
            user,
            manages,
            enrolled,
            gate,
            visible_groups,
            mode,
            own_groups,
        },
    ))
}

pub async fn find(course: &Course, kind: &str, id: i64) -> laravel::Result<CollaborativeActivity> {
    CollaborativeActivity::query()
        .filter(
            CollaborativeActivity::id.eq(id)
                & CollaborativeActivity::course_id.eq(course.id)
                & CollaborativeActivity::kind.eq(kind),
        )
        .first()
        .await?
        .or_abort(404)
}

/// Course staff only: the activity in this course, of any collaborative kind.
pub async fn find_managed(user: &User, course: &Course, id: i64) -> laravel::Result<CollaborativeActivity> {
    laravel::abort_unless(user.can(CoursePolicy::manage, course).await?, 404)?;
    CollaborativeActivity::query()
        .filter(CollaborativeActivity::id.eq(id) & CollaborativeActivity::course_id.eq(course.id))
        .first()
        .await?
        .or_abort(404)
}

pub struct NewActivity<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub intro: Option<String>,
    pub section: &'a CourseSection,
    pub settings: Value,
}

/// Creates the activity record, its outline module, and (for graded kinds) its grade items.
pub async fn create(actor: &User, course: &Course, new: NewActivity<'_>) -> laravel::Result<CollaborativeActivity> {
    laravel::abort_unless(KINDS.contains(&new.kind), 422)?;
    let section_id = new.section.id;
    let position = db::query!(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM collaborative_activities WHERE section_id = {section_id}"
    )
    .scalar::<i32>()
    .await?
    .unwrap_or(0);

    let mut activity = create!(CollaborativeActivity {
        course_id: course.id,
        section_id: Some(new.section.id),
        kind: new.kind,
        title: new.title.trim(),
        intro: new.intro,
        position,
        settings: new.settings,
    })
    .await?;

    let (primary, secondary) = match new.kind {
        "workshop" => (Some("submission"), Some("assessment")),
        "glossary" | "database" | "h5p" => (Some("grade"), None),
        _ => (None, None),
    };
    let mut assessment_id = None;
    let mut secondary_id = None;
    if let Some(label) = primary {
        assessment_id = Some(grade_item(course, &activity, label).await?.id);
    }
    if let Some(label) = secondary {
        secondary_id = Some(grade_item(course, &activity, label).await?.id);
    }
    if assessment_id.is_some() {
        update!(activity {
            assessment_id,
            secondary_assessment_id: secondary_id,
        })
        .await?;
    }

    outline::reconcile(course.id).await?;
    if let Some(module) = crate::models::CourseModule::query()
        .filter(
            crate::models::CourseModule::course_id.eq(course.id)
                & crate::models::CourseModule::kind.eq(new.kind)
                & crate::models::CourseModule::ref_id.eq(activity.id),
        )
        .first()
        .await?
    {
        outline::module_created(actor, course, &module).await?;
    }

    Ok(activity)
}

/// A gradebook column for one of the activity's grades. The assessment is a plain assignment the
/// learner never opens directly; grades are written by the activity.
async fn grade_item(course: &Course, activity: &CollaborativeActivity, label: &str) -> laravel::Result<Assessment> {
    let title = match (activity.kind.as_str(), label) {
        ("workshop", "submission") => format!("{} (submission)", activity.title),
        ("workshop", _) => format!("{} (assessment)", activity.title),
        _ => activity.title.clone(),
    };
    let section_id: Option<i64> = None;

    create!(Assessment {
        course_id: course.id,
        section_id,
        title,
        description: format!("Graded by the {} activity \"{}\".", activity.kind, activity.title),
        kind: AssessmentType::Assignment,
        passing_score: 0,
    })
    .await
}

/// Ids of assessments that only exist as grade items for collaborative activities, so the
/// outline and assessment lists can leave them out.
pub async fn grade_item_ids(course_id: i64) -> laravel::Result<Vec<i64>> {
    db::query!(
        "SELECT assessment_id FROM collaborative_activities WHERE course_id = {course_id} AND assessment_id IS NOT NULL
         UNION SELECT secondary_assessment_id FROM collaborative_activities
         WHERE course_id = {course_id} AND secondary_assessment_id IS NOT NULL"
    )
    .select_as::<i64>()
    .await
}

/// Writes a learner's grade (0–100) into one of the activity's gradebook items. `None` clears it.
pub async fn record_grade(assessment_id: Option<i64>, user_id: i64, percent: Option<f64>) -> laravel::Result<()> {
    let Some(assessment_id) = assessment_id else {
        return Ok(());
    };
    let Some(assessment) = Assessment::find(assessment_id).await? else {
        return Ok(());
    };
    let existing = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id) & AssessmentSubmission::user_id.eq(user_id))
        .first()
        .await?;

    let Some(percent) = percent else {
        if let Some(submission) = existing {
            submission.delete().await?;
        }
        return Ok(());
    };
    let score = percent.round().clamp(0.0, 100.0) as i32;
    let now = laravel::now().timestamp();
    let submission = match existing {
        Some(mut submission) => {
            if submission.score == score && submission.status == SubmissionStatus::Graded {
                return Ok(());
            }
            update!(submission {
                score,
                passed: score >= assessment.passing_score,
                status: SubmissionStatus::Graded,
                graded_at: Some(now),
            })
            .await?;
            submission
        }
        None => {
            create!(AssessmentSubmission {
                assessment_id: assessment.id,
                user_id,
                attempt_number: 1,
                score,
                passed: score >= assessment.passing_score,
                status: SubmissionStatus::Graded,
                graded_at: Some(now),
            })
            .await?
        }
    };
    assessments::after_graded(&submission, &assessment).await
}

/// Records a collaboration lifecycle event for automations and webhooks.
pub async fn record_event(
    kind: &str,
    course: &Course,
    activity: &CollaborativeActivity,
    user_id: Option<i64>,
    extra: Value,
    key: String,
) -> laravel::Result<()> {
    let mut payload = json!({
        "course": { "id": course.id, "title": course.title, "slug": course.slug },
        "activity": { "id": activity.id, "kind": activity.kind, "title": activity.title },
    });
    if let (Some(target), Value::Object(extra)) = (payload.as_object_mut(), extra) {
        target.extend(extra);
    }

    events::record(NewEvent {
        kind,
        organization_id: course.organization_id,
        user_id,
        course_id: Some(course.id),
        payload,
        idempotency_key: Some(format!("{kind}:{key}")),
    })
    .await
}

/// Re-evaluates the learner's completion after they contribute, so "N entries" rules tick over.
pub async fn progress_changed(user_id: i64, course: &Course) -> laravel::Result<()> {
    crate::actions::completion_hook::course_progress_changed(user_id, course.id).await
}

/// Display names for user ids, for listings that show who wrote what.
pub async fn names(user_ids: &[i64]) -> laravel::Result<std::collections::HashMap<i64, String>> {
    if user_ids.is_empty() {
        return Ok(Default::default());
    }
    Ok(User::query()
        .filter(User::id.is_in(user_ids.to_vec()))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect())
}

/// The course's learners (active or completed students), in name order.
pub async fn learners(course_id: i64) -> laravel::Result<Vec<User>> {
    let ids = db::query!(
        "SELECT e.user_id FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
         ORDER BY u.name, u.id"
    )
    .select_as::<i64>()
    .await?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut users = User::query().filter(User::id.is_in(ids.clone())).get().await?;
    users.sort_by_key(|user| ids.iter().position(|id| *id == user.id));
    Ok(users)
}

pub fn course_ref(course: &Course) -> Value {
    json!({ "id": course.id, "title": course.title, "slug": course.slug })
}

/// Fields every page shows about the activity itself.
pub fn activity_ref(course: &Course, activity: &CollaborativeActivity) -> Value {
    json!({
        "id": activity.id,
        "kind": activity.kind,
        "title": activity.title,
        "intro": activity.intro.as_deref().map(crate::support::lesson_content::render_markdown),
        "opens_at": activity.opens_at,
        "closes_at": activity.closes_at,
        "learner_url": learner_url(course, activity),
        "teacher_url": teacher_url(course, activity),
    })
}
