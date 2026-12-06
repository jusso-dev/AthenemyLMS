//! Organisation badges at `/dashboard/badges`, and site badges for site admins (`?site=1`).

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use super::{BadgeForm, BadgeRow, authorize_manage, check, recipients, store_image};
use crate::actions::{audit, badges};
use crate::http::handlers::organizations::managed;
use crate::models::{BadgeClass, Organization, User};

#[laravel::query]
pub struct BadgeScope {
    pub organization: Option<i64>,
    #[default]
    pub site: bool,
}

/// What the badge editor needs to build criteria: the organisation's courses, assessments,
/// competencies and cohorts.
#[derive(Serialize)]
pub struct CriteriaOptions {
    courses: Vec<Option_>,
    assessments: Vec<Option_>,
    competencies: Vec<Option_>,
    cohorts: Vec<Option_>,
    roles: &'static [&'static str],
}

#[derive(Serialize, db::FromRow)]
pub struct Option_ {
    id: i64,
    label: String,
}

pub async fn criteria_options(
    organization_id: Option<i64>,
    course_id: Option<i64>,
) -> laravel::Result<CriteriaOptions> {
    let courses = db::query!(
        "SELECT id, title AS label FROM courses
         WHERE ({organization_id} IS NULL OR organization_id = {organization_id})
           AND ({course_id} IS NULL OR id = {course_id})
         ORDER BY title, id LIMIT 500"
    )
    .select_as::<Option_>()
    .await?;
    let assessments = db::query!(
        "SELECT a.id, c.title || ' — ' || a.title AS label FROM assessments a JOIN courses c ON c.id = a.course_id
         WHERE ({organization_id} IS NULL OR c.organization_id = {organization_id})
           AND ({course_id} IS NULL OR c.id = {course_id})
         ORDER BY c.title, a.position, a.id LIMIT 500"
    )
    .select_as::<Option_>()
    .await?;
    let competencies = db::query!(
        "SELECT c.id, f.name || ' — ' || c.id_number || ' ' || c.short_name AS label
         FROM competencies c JOIN competency_frameworks f ON f.id = c.framework_id
         WHERE ({organization_id} IS NULL OR f.organization_id = {organization_id})
         ORDER BY f.name, c.position, c.id LIMIT 1000"
    )
    .select_as::<Option_>()
    .await?;
    let cohorts = db::query!(
        "SELECT ch.id, c.title || ' — ' || ch.name AS label FROM cohorts ch JOIN courses c ON c.id = ch.course_id
         WHERE ({organization_id} IS NULL OR c.organization_id = {organization_id})
           AND ({course_id} IS NULL OR c.id = {course_id})
         ORDER BY c.title, ch.name, ch.id LIMIT 500"
    )
    .select_as::<Option_>()
    .await?;

    Ok(CriteriaOptions {
        courses,
        assessments,
        competencies,
        cohorts,
        roles: badges::MANUAL_ROLES,
    })
}

/// The organisation (or `None` for site badges) the user may manage badges in.
async fn scope(user: &User, scope: &BadgeScope) -> laravel::Result<Option<Organization>> {
    if scope.site {
        if !user.is_admin() {
            return Err(laravel::abort(404));
        }
        return Ok(None);
    }

    managed(user, scope.organization, "badges.manage").await.map(Some)
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<BadgeScope>,
) -> laravel::Result<Page> {
    let organization = scope(&user, &filter).await?;
    let organization_id = organization.as_ref().map(|organization| organization.id);
    let badges = db::query!(
        "SELECT b.id, b.uuid, b.name, b.description, b.status, b.course_id, c.title AS course_title, b.expiry_days,
                (SELECT COUNT(*) FROM badge_awards a WHERE a.badge_class_id = b.id AND a.revoked_at IS NULL) AS awarded
         FROM badge_classes b LEFT JOIN courses c ON c.id = b.course_id
         WHERE ({organization_id} IS NULL AND b.organization_id IS NULL AND b.course_id IS NULL)
            OR b.organization_id = {organization_id}
         ORDER BY b.status = 'active' DESC, b.name, b.id"
    )
    .select_as::<BadgeRow>()
    .await?;
    let options = criteria_options(organization_id, None).await?;
    let site = filter.site;

    Ok(inertia::render(
        "badges/Index",
        props! { organization, badges, options, site },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<BadgeScope>,
    Valid(form): Valid<BadgeForm>,
) -> laravel::Result<Redirect> {
    let organization = scope(&user, &filter).await?;
    let organization_id = organization.as_ref().map(|organization| organization.id);
    let valid = check(&form, organization_id, None).await?;

    let mut badge = create!(BadgeClass {
        uuid: laravel::str::uuid().to_string(),
        organization_id,
        course_id: None::<i64>,
        name: &form.name,
        description: &form.description,
        criteria_narrative: form.criteria_narrative.as_deref(),
        criteria: badges::criteria_json(&valid.criteria),
        aggregation: &form.aggregation,
        expiry_days: form.expiry_days,
        status: &form.status,
        created_by_id: user.id,
    })
    .await?;
    if let Some((path, kind)) = store_image(&badge, valid.image).await? {
        update!(badge {
            image_path: path,
            image_type: kind
        })
        .await?;
    }
    audit::log(
        organization_id,
        Some(user.id),
        "badge.created",
        "badge_class",
        badge.id,
        json!({ "name": badge.name }),
    )
    .await?;
    let awarded = badges::award_existing_earners(&badge).await?;

    inertia::flash("toast", created_message(awarded))?;
    Ok(Redirect::to(format!("/dashboard/badges/{}", badge.id)))
}

pub fn created_message(awarded: usize) -> String {
    match awarded {
        0 => "Badge saved.".to_owned(),
        1 => "Badge saved and awarded to 1 learner who already qualifies.".to_owned(),
        n => format!("Badge saved and awarded to {n} learners who already qualify."),
    }
}

pub async fn show(Authenticated(user): Authenticated<User>, badge: BadgeClass) -> laravel::Result<Page> {
    authorize_manage(&user, &badge).await?;
    let recipients = recipients(badge.id).await?;
    let options = criteria_options(badge.organization_id, badge.course_id).await?;
    let organization = badges::organization(&badge).await?;
    let can_award = badges::can_award(&user, &badge).await?;
    let learners = learner_options(&badge).await?;
    let has_image = badge.image_path.is_some();

    Ok(inertia::render(
        "badges/Show",
        props! { badge, organization, recipients, options, can_award, learners, has_image },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut badge: BadgeClass,
    Valid(form): Valid<BadgeForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &badge).await?;
    let valid = check(&form, badge.organization_id, badge.course_id).await?;

    let (image_path, image_type) = match store_image(&badge, valid.image).await? {
        Some((path, kind)) => (Some(path), Some(kind)),
        None => (badge.image_path.clone(), badge.image_type.clone()),
    };
    update!(badge {
        name: &form.name,
        description: &form.description,
        criteria_narrative: form.criteria_narrative.as_deref(),
        criteria: badges::criteria_json(&valid.criteria),
        aggregation: &form.aggregation,
        expiry_days: form.expiry_days,
        status: &form.status,
        image_path,
        image_type,
    })
    .await?;
    audit::log(
        badge.organization_id,
        Some(user.id),
        "badge.updated",
        "badge_class",
        badge.id,
        json!({ "name": badge.name }),
    )
    .await?;
    let awarded = badges::award_existing_earners(&badge).await?;

    inertia::flash("toast", created_message(awarded))?;
    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, badge: BadgeClass) -> laravel::Result<Redirect> {
    authorize_manage(&user, &badge).await?;
    let issued = crate::models::BadgeAward::query()
        .filter(crate::models::BadgeAward::badge_class_id.eq(badge.id))
        .exists()
        .await?;

    let mut badge = badge;
    if issued {
        update!(badge { status: "archived" }).await?;
        inertia::flash("toast", "Badge archived. Issued badges stay verifiable.")?;
    } else {
        badge.clone().delete().await?;
        inertia::flash("toast", "Badge deleted.")?;
    }
    audit::log(
        badge.organization_id,
        Some(user.id),
        "badge.deleted",
        "badge_class",
        badge.id,
        json!({ "archived": issued }),
    )
    .await?;

    Ok(match badge.course_id {
        Some(course_id) => match crate::models::Course::find(course_id).await? {
            Some(course) => Redirect::to(format!("/dashboard/courses/{}/badges", course.slug)),
            None => Redirect::to("/dashboard/badges"),
        },
        None if badge.organization_id.is_none() => Redirect::to("/dashboard/badges?site=1"),
        None => Redirect::to("/dashboard/badges"),
    })
}

#[derive(Serialize, db::FromRow)]
pub struct LearnerOption {
    id: i64,
    name: String,
    email: String,
}

/// People who may receive the badge by hand: course learners, or organisation members.
async fn learner_options(badge: &BadgeClass) -> laravel::Result<Vec<LearnerOption>> {
    let (organization_id, course_id) = (badge.organization_id, badge.course_id);
    match (course_id, organization_id) {
        (Some(course_id), _) => {
            db::query!(
                "SELECT u.id, u.name, u.email FROM enrollments e JOIN users u ON u.id = e.user_id
                 WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed')
                 ORDER BY u.name, u.id LIMIT 1000"
            )
            .select_as::<LearnerOption>()
            .await
        }
        (None, Some(organization_id)) => {
            db::query!(
                "SELECT u.id, u.name, u.email FROM organization_memberships m JOIN users u ON u.id = m.user_id
                 WHERE m.organization_id = {organization_id}
                 ORDER BY u.name, u.id LIMIT 1000"
            )
            .select_as::<LearnerOption>()
            .await
        }
        (None, None) => {
            db::query!("SELECT id, name, email FROM users WHERE suspended_at IS NULL ORDER BY name, id LIMIT 1000")
                .select_as::<LearnerOption>()
                .await
        }
    }
}
