use laravel::db;
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::audit;
use crate::actions::automations::preferences::{self, Channel};
use crate::actions::events::{self, NewEvent};
use crate::models::{
    Assessment, AssessmentSubmission, BadgeAward, BadgeClass, Cohort, CohortMembership, Competency,
    CompetencyFramework, Course, Enrollment, NotificationDelivery, Organization, OrganizationMembership, User,
    UserCompetency,
};
use crate::support::badges as open_badges;

/// One requirement a learner must meet; a badge combines them with `all` or `any`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Criterion {
    CourseCompletion {
        course_id: i64,
    },
    CoursesCompleted {
        course_ids: Vec<i64>,
        count: i64,
    },
    AssessmentPassed {
        assessment_id: i64,
        #[serde(default)]
        min_score: Option<i32>,
    },
    CompetencyProficient {
        competency_id: i64,
    },
    Manual {
        #[serde(default)]
        roles: Vec<String>,
    },
    CohortMember {
        cohort_id: i64,
    },
}

impl Criterion {
    fn is_automatic(&self) -> bool {
        !matches!(self, Self::Manual { .. })
    }
}

pub const MANUAL_ROLES: &[&str] = &["owner", "admin", "instructor"];

pub fn criteria(badge: &BadgeClass) -> Vec<Criterion> {
    serde_json::from_value(badge.criteria.clone()).unwrap_or_default()
}

/// Parses and checks submitted criteria: every referenced record must belong to the badge's scope.
pub async fn parse_criteria(
    raw: &str,
    organization_id: Option<i64>,
    course_id: Option<i64>,
) -> laravel::Result<Result<Vec<Criterion>, String>> {
    let Ok(criteria) = serde_json::from_str::<Vec<Criterion>>(raw) else {
        return Ok(Err("The criteria are not in a recognised format.".into()));
    };
    if criteria.is_empty() {
        return Ok(Err("Add at least one criterion.".into()));
    }
    if criteria.len() > 20 {
        return Ok(Err("A badge can have at most 20 criteria.".into()));
    }

    for criterion in &criteria {
        if let Some(problem) = criterion_problem(criterion, organization_id, course_id).await? {
            return Ok(Err(problem));
        }
    }

    Ok(Ok(criteria))
}

async fn criterion_problem(
    criterion: &Criterion,
    organization_id: Option<i64>,
    course_id: Option<i64>,
) -> laravel::Result<Option<String>> {
    Ok(match criterion {
        Criterion::CourseCompletion { course_id: id } => (!course_in_scope(*id, organization_id, course_id).await?)
            .then(|| "Pick a course from this organisation.".into()),
        Criterion::CoursesCompleted { course_ids, count } => {
            if course_ids.is_empty() || course_ids.len() > 50 {
                Some("Choose between 1 and 50 courses.".into())
            } else if *count < 1 || *count > course_ids.len() as i64 {
                Some("The number of courses must be between 1 and the number chosen.".into())
            } else {
                let mut problem = None;
                for id in course_ids {
                    if !course_in_scope(*id, organization_id, None).await? {
                        problem = Some("Pick courses from this organisation.".into());
                        break;
                    }
                }
                problem
            }
        }
        Criterion::AssessmentPassed {
            assessment_id,
            min_score,
        } => {
            if min_score.is_some_and(|score| !(0..=100).contains(&score)) {
                Some("The minimum grade must be between 0 and 100.".into())
            } else {
                match Assessment::find(*assessment_id).await? {
                    Some(assessment) if course_in_scope(assessment.course_id, organization_id, course_id).await? => {
                        None
                    }
                    _ => Some("Pick an assessment from this organisation.".into()),
                }
            }
        }
        Criterion::CompetencyProficient { competency_id } => (!competency_in_scope(*competency_id, organization_id)
            .await?)
            .then(|| "Pick a competency from this organisation's frameworks.".into()),
        Criterion::Manual { roles } => {
            if roles.iter().any(|role| !MANUAL_ROLES.contains(&role.as_str())) {
                Some("Manual award roles must be owner, admin, or instructor.".into())
            } else {
                None
            }
        }
        Criterion::CohortMember { cohort_id } => match Cohort::find(*cohort_id).await? {
            Some(cohort) if course_in_scope(cohort.course_id, organization_id, course_id).await? => None,
            _ => Some("Pick a cohort from this organisation.".into()),
        },
    })
}

async fn course_in_scope(id: i64, organization_id: Option<i64>, course_id: Option<i64>) -> laravel::Result<bool> {
    if course_id.is_some_and(|course_id| course_id != id) {
        return Ok(false);
    }
    let Some(course) = Course::find(id).await? else {
        return Ok(false);
    };

    Ok(match organization_id {
        Some(organization_id) => course.organization_id == Some(organization_id),
        None => true,
    })
}

async fn competency_in_scope(id: i64, organization_id: Option<i64>) -> laravel::Result<bool> {
    let Some(competency) = Competency::find(id).await? else {
        return Ok(false);
    };
    let Some(framework) = CompetencyFramework::find(competency.framework_id).await? else {
        return Ok(false);
    };

    Ok(organization_id.is_none_or(|organization_id| framework.organization_id == organization_id))
}

/// Whether the learner meets the badge's automatic criteria. Manual criteria are only ever met by
/// a person awarding the badge, so an `all` badge with a manual criterion never awards itself.
pub async fn is_earned(badge: &BadgeClass, user_id: i64) -> laravel::Result<bool> {
    let criteria = criteria(badge);
    if criteria.is_empty() {
        return Ok(false);
    }
    let any = badge.aggregation == "any";

    for criterion in &criteria {
        let met = criterion.is_automatic() && is_met(criterion, user_id).await?;
        if any && met {
            return Ok(true);
        }
        if !any && !met {
            return Ok(false);
        }
    }

    Ok(!any)
}

async fn is_met(criterion: &Criterion, user_id: i64) -> laravel::Result<bool> {
    match criterion {
        Criterion::CourseCompletion { course_id } => {
            Enrollment::query()
                .filter(Enrollment::user_id.eq(user_id) & Enrollment::course_id.eq(*course_id))
                .filter(Enrollment::completed_at.is_not_null())
                .exists()
                .await
        }
        Criterion::CoursesCompleted { course_ids, count } => {
            let completed = Enrollment::query()
                .filter(Enrollment::user_id.eq(user_id) & Enrollment::course_id.is_in(course_ids.clone()))
                .filter(Enrollment::completed_at.is_not_null())
                .count()
                .await?;
            Ok(completed as i64 >= *count)
        }
        Criterion::AssessmentPassed {
            assessment_id,
            min_score,
        } => {
            AssessmentSubmission::query()
                .filter(AssessmentSubmission::assessment_id.eq(*assessment_id))
                .filter(AssessmentSubmission::user_id.eq(user_id))
                .filter(AssessmentSubmission::passed.eq(true) & AssessmentSubmission::is_preview.eq(false))
                .filter(AssessmentSubmission::score.ge(min_score.unwrap_or(0)))
                .exists()
                .await
        }
        Criterion::CompetencyProficient { competency_id } => {
            UserCompetency::query()
                .filter(UserCompetency::user_id.eq(user_id) & UserCompetency::competency_id.eq(*competency_id))
                .filter(UserCompetency::proficient.eq(true))
                .exists()
                .await
        }
        Criterion::Manual { .. } => Ok(false),
        Criterion::CohortMember { cohort_id } => {
            CohortMembership::query()
                .filter(CohortMembership::cohort_id.eq(*cohort_id) & CohortMembership::user_id.eq(user_id))
                .exists()
                .await
        }
    }
}

/// Awards every active badge the learner has newly earned in the organisation (plus site badges).
pub async fn evaluate_user(user_id: i64, organization_id: Option<i64>) -> laravel::Result<Vec<BadgeAward>> {
    let Some(user) = User::find(user_id).await? else {
        return Ok(Vec::new());
    };
    let held: Vec<i64> = BadgeAward::query()
        .filter(BadgeAward::user_id.eq(user_id) & BadgeAward::revoked_at.is_null())
        .pluck(BadgeAward::badge_class_id)
        .await?;
    let candidates = BadgeClass::query()
        .filter(BadgeClass::status.eq("active"))
        .filter(match organization_id {
            Some(id) => BadgeClass::organization_id.eq(id) | BadgeClass::organization_id.is_null(),
            None => BadgeClass::organization_id.is_null(),
        })
        .filter(BadgeClass::id.is_not_in(held))
        .order_by(BadgeClass::id)
        .get()
        .await?;

    let mut awarded = Vec::new();
    for badge in candidates {
        if is_earned(&badge, user_id).await?
            && let Some(award) = award(&badge, &user, "auto", None, None).await?
        {
            awarded.push(award);
        }
    }

    Ok(awarded)
}

/// Awards an active badge to everyone who already meets its criteria, as Moodle does when a badge is enabled.
pub async fn award_existing_earners(badge: &BadgeClass) -> laravel::Result<usize> {
    if !badge.is_active() {
        return Ok(0);
    }

    let mut awarded = 0;
    for user_id in candidate_users(badge).await? {
        let Some(user) = User::find(user_id).await? else {
            continue;
        };
        if is_earned(badge, user_id).await? && award(badge, &user, "auto", None, None).await?.is_some() {
            awarded += 1;
        }
    }

    Ok(awarded)
}

async fn candidate_users(badge: &BadgeClass) -> laravel::Result<Vec<i64>> {
    let mut ids = Vec::new();
    for criterion in criteria(badge) {
        let found: Vec<i64> = match criterion {
            Criterion::CourseCompletion { course_id } => completed_learners(vec![course_id]).await?,
            Criterion::CoursesCompleted { course_ids, .. } => completed_learners(course_ids).await?,
            Criterion::AssessmentPassed { assessment_id, .. } => {
                AssessmentSubmission::query()
                    .filter(AssessmentSubmission::assessment_id.eq(assessment_id))
                    .filter(AssessmentSubmission::passed.eq(true))
                    .pluck(AssessmentSubmission::user_id)
                    .await?
            }
            Criterion::CompetencyProficient { competency_id } => {
                UserCompetency::query()
                    .filter(UserCompetency::competency_id.eq(competency_id) & UserCompetency::proficient.eq(true))
                    .pluck(UserCompetency::user_id)
                    .await?
            }
            Criterion::CohortMember { cohort_id } => {
                CohortMembership::query()
                    .filter(CohortMembership::cohort_id.eq(cohort_id))
                    .pluck(CohortMembership::user_id)
                    .await?
            }
            Criterion::Manual { .. } => Vec::new(),
        };
        ids.extend(found);
    }
    ids.sort_unstable();
    ids.dedup();

    Ok(ids)
}

async fn completed_learners(course_ids: Vec<i64>) -> laravel::Result<Vec<i64>> {
    Enrollment::query()
        .filter(Enrollment::course_id.is_in(course_ids) & Enrollment::completed_at.is_not_null())
        .pluck(Enrollment::user_id)
        .await
}

/// Issues the badge unless the learner already holds a live award; returns the new award only.
pub async fn award(
    badge: &BadgeClass,
    user: &User,
    method: &str,
    reason: Option<&str>,
    actor: Option<&User>,
) -> laravel::Result<Option<BadgeAward>> {
    let uuid = laravel::str::uuid().to_string();
    let salt = laravel::str::random(16);
    let hash = open_badges::recipient_hash(&user.email, &salt);
    let issued_at = laravel::now().timestamp();
    let expires_at = badge
        .expiry_days
        .map(|days| (laravel::now() + i64::from(days).days()).timestamp());
    let (badge_id, user_id, actor_id, now) = (badge.id, user.id, actor.map(|actor| actor.id), issued_at);

    let inserted = db::query!(
        "INSERT INTO badge_awards
            (uuid, badge_class_id, user_id, method, reason, recipient_salt, recipient_hash, awarded_by_id,
             issued_at, expires_at, created_at, updated_at)
         VALUES ({uuid}, {badge_id}, {user_id}, {method}, {reason}, {salt}, {hash}, {actor_id},
                 {issued_at}, {expires_at}, {now}, {now})
         ON CONFLICT (badge_class_id, user_id) WHERE revoked_at IS NULL DO NOTHING
         RETURNING id"
    )
    .insert_returning_id()
    .await?;
    let Some(id) = inserted else {
        return Ok(None);
    };
    let award = BadgeAward::find_or_fail(id).await?;

    events::record(NewEvent {
        kind: "badge.awarded",
        organization_id: badge.organization_id,
        user_id: Some(user.id),
        course_id: badge.course_id,
        payload: json!({
            "badge": { "id": badge.id, "uuid": badge.uuid, "name": badge.name, "scope": badge.scope() },
            "award": {
                "uuid": award.uuid,
                "method": award.method,
                "issued_at": award.issued_at,
                "expires_at": award.expires_at,
                "url": open_badges::assertion_url(&award),
            },
            "user": { "id": user.id, "name": user.name, "email": user.email },
        }),
        idempotency_key: Some(format!("badge.awarded:{}", award.uuid)),
    })
    .await?;
    notify(badge, &award, user).await?;

    if let Some(actor) = actor {
        audit::log(
            badge.organization_id,
            Some(actor.id),
            "badge.awarded",
            "badge_award",
            award.id,
            json!({ "badge_id": badge.id, "user_id": user.id, "reason": reason }),
        )
        .await?;
    }

    Ok(Some(award))
}

pub async fn revoke(award: &mut BadgeAward, actor: &User, reason: &str) -> laravel::Result<()> {
    if award.is_revoked() {
        return Ok(());
    }
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;

    update!(award {
        revoked_at: laravel::now(),
        revoked_by_id: actor.id,
        revocation_reason: reason,
    })
    .await?;

    audit::log(
        badge.organization_id,
        Some(actor.id),
        "badge.revoked",
        "badge_award",
        award.id,
        json!({ "badge_id": badge.id, "user_id": award.user_id, "reason": reason }),
    )
    .await
}

async fn notify(badge: &BadgeClass, award: &BadgeAward, user: &User) -> laravel::Result<()> {
    if !preferences::allows(user.id, "progress", Channel::InApp).await? {
        return Ok(());
    }

    create!(NotificationDelivery {
        organization_id: badge.organization_id,
        user_id: user.id,
        channel: "in_app",
        recipient: format!("user:{}", user.id),
        template: "badge_awarded",
        subject: format!("You earned the {} badge", badge.name),
        status: "sent",
        metadata: json!({
            "url": format!("/dashboard/my-badges/{}", award.uuid),
            "event_type": "badge.awarded",
            "badge_id": badge.id,
        }),
        idempotency_key: format!("badge.awarded:{}:in_app", award.uuid),
        sent_at: laravel::now(),
    })
    .await?;

    Ok(())
}

/// Who may award a badge by hand: its managers, plus members whose base role a manual criterion names.
pub async fn can_award(user: &User, badge: &BadgeClass) -> laravel::Result<bool> {
    if can_manage(user, badge).await? {
        return Ok(true);
    }
    let Some(organization_id) = badge.organization_id else {
        return Ok(false);
    };
    let Some(membership) = OrganizationMembership::find_for(organization_id, user.id).await? else {
        return Ok(false);
    };
    let role = serde_json::to_value(membership.role)?;

    Ok(criteria(badge).iter().any(|criterion| match criterion {
        Criterion::Manual { roles } => roles.iter().any(|allowed| role.as_str() == Some(allowed)),
        _ => false,
    }))
}

/// Site badges belong to site admins, organisation badges to `badges.manage`, and course badges
/// to anyone who manages the course.
pub async fn can_manage(user: &User, badge: &BadgeClass) -> laravel::Result<bool> {
    if user.is_admin() {
        return Ok(true);
    }
    if let Some(course_id) = badge.course_id {
        let course = Course::find_or_fail(course_id).await?;
        if crate::models::CoursePolicy::manage(user, &course).await? {
            return Ok(true);
        }
    }
    match badge.organization_id {
        Some(organization_id) => {
            OrganizationMembership::has_capability(organization_id, user.id, "badges.manage").await
        }
        None => Ok(false),
    }
}

pub fn image_path(badge: &BadgeClass, extension: &str) -> String {
    format!("badges/{}-{}.{extension}", badge.uuid, laravel::str::random(6))
}

/// The badge class artwork: the uploaded image, or a generated SVG medallion.
pub async fn image(badge: &BadgeClass) -> laravel::Result<(Vec<u8>, &'static str)> {
    if let Some(path) = &badge.image_path {
        let bytes = storage::disk(&crate::support::storage::private())?.get(path).await?;
        let kind = if open_badges::is_png(&bytes) {
            "image/png"
        } else {
            "image/svg+xml"
        };
        return Ok((bytes.to_vec(), kind));
    }

    Ok((open_badges::default_svg(&badge.name).into_bytes(), "image/svg+xml"))
}

/// The award's image with the hosted assertion baked in, as Open Badges backpacks expect.
pub async fn baked_image(award: &BadgeAward, badge: &BadgeClass) -> laravel::Result<(Vec<u8>, &'static str)> {
    let (bytes, kind) = image(badge).await?;
    let assertion = open_badges::assertion_json(award, badge).to_string();

    if kind == "image/png" {
        let baked = open_badges::bake_png(&bytes, &assertion)
            .ok_or_else(|| laravel::Error::msg("badge image is not a valid PNG"))?;
        return Ok((baked, kind));
    }

    let svg = String::from_utf8_lossy(&bytes);
    let baked = open_badges::bake_svg(&svg, &open_badges::assertion_url(award), &assertion)
        .ok_or_else(|| laravel::Error::msg("badge image is not a valid SVG"))?;
    Ok((baked.into_bytes(), kind))
}

pub async fn organization(badge: &BadgeClass) -> laravel::Result<Option<Organization>> {
    match badge.organization_id {
        Some(id) => Organization::find(id).await,
        None => Ok(None),
    }
}

/// What a learner sees for each award: the badge, its state, and where to share it.
#[derive(Serialize)]
pub struct AwardSummary {
    pub uuid: String,
    pub badge_name: String,
    pub badge_description: String,
    pub badge_uuid: String,
    pub image_url: String,
    pub issuer: String,
    pub course: Option<String>,
    pub method: String,
    pub issued_at: laravel::time::Timestamp,
    pub expires_at: Option<laravel::time::Timestamp>,
    pub state: &'static str,
    pub public_url: String,
}

pub async fn summaries_for(user_id: i64, limit: Option<i64>) -> laravel::Result<Vec<AwardSummary>> {
    let mut query = BadgeAward::query()
        .filter(BadgeAward::user_id.eq(user_id) & BadgeAward::revoked_at.is_null())
        .order_by(BadgeAward::issued_at.desc())
        .order_by(BadgeAward::id.desc());
    if let Some(limit) = limit {
        query = query.limit(limit as u64);
    }
    let awards = query.get().await?;

    let mut summaries = Vec::with_capacity(awards.len());
    for award in awards {
        let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
        summaries.push(summary(award, &badge).await?);
    }

    Ok(summaries)
}

pub async fn summary(award: BadgeAward, badge: &BadgeClass) -> laravel::Result<AwardSummary> {
    let issuer = match organization(badge).await? {
        Some(organization) => organization.name,
        None => laravel::config().app.name.clone(),
    };
    let course = match badge.course_id {
        Some(id) => Course::find(id).await?.map(|course| course.title),
        None => None,
    };

    Ok(AwardSummary {
        state: award.state(),
        public_url: open_badges::assertion_url(&award),
        image_url: format!("/badges/{}/image", badge.uuid),
        uuid: award.uuid,
        badge_name: badge.name.clone(),
        badge_description: badge.description.clone(),
        badge_uuid: badge.uuid.clone(),
        issuer,
        course,
        method: award.method,
        issued_at: award.issued_at,
        expires_at: award.expires_at,
    })
}

pub fn criteria_json(criteria: &[Criterion]) -> Value {
    serde_json::to_value(criteria).unwrap_or_else(|_| json!([]))
}
