//! `/api/v1` read endpoints for badges, competency frameworks, and learning plans.

use laravel::db;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::{competencies, learning_plans};
use crate::models::{
    BadgeAward, BadgeClass, CompetencyFramework, LearningPlan, OrganizationMembership, PlanStatus, ProficiencyScale,
};
use crate::support::badges as open_badges;
use crate::support::developer::api::{ApiClient, ApiError, ApiResult};

/// A member's badges from this organisation (and site badges), newest first.
pub async fn user_badges(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("badges:read")?;
    member(&client, id).await?;

    let organization_id = client.organization_id;
    let badge_ids: Vec<i64> = BadgeClass::query()
        .filter(BadgeClass::organization_id.eq(organization_id) | BadgeClass::organization_id.is_null())
        .pluck(BadgeClass::id)
        .await?;
    let awards = BadgeAward::query()
        .filter(BadgeAward::user_id.eq(id) & BadgeAward::badge_class_id.is_in(badge_ids))
        .order_by(BadgeAward::issued_at.desc())
        .order_by(BadgeAward::id.desc())
        .limit(500)
        .get()
        .await?;

    let mut data = Vec::with_capacity(awards.len());
    for award in awards {
        let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
        data.push(json!({
            "uuid": award.uuid,
            "state": award.state(),
            "method": award.method,
            "issued_at": award.issued_at,
            "expires_at": award.expires_at,
            "revoked_at": award.revoked_at,
            "assertion_url": open_badges::assertion_url(&award),
            "badge": {
                "id": badge.id,
                "uuid": badge.uuid,
                "name": badge.name,
                "description": badge.description,
                "scope": badge.scope(),
                "course_id": badge.course_id,
                "image_url": open_badges::class_image_url(&badge),
            },
        }));
    }

    Ok(Json(json!({ "data": data })))
}

pub async fn frameworks_index(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("competencies:read")?;
    let frameworks = CompetencyFramework::query()
        .filter(CompetencyFramework::organization_id.eq(client.organization_id))
        .order_by(CompetencyFramework::name)
        .order_by(CompetencyFramework::id)
        .get()
        .await?;

    let mut data = Vec::with_capacity(frameworks.len());
    for framework in frameworks {
        let scale = ProficiencyScale::find_or_fail(framework.scale_id).await?;
        let competencies = competencies::tree(framework.id).await?;
        data.push(json!({
            "id": framework.id,
            "name": framework.name,
            "id_number": framework.id_number,
            "description": framework.description,
            "scale": { "id": scale.id, "name": scale.name, "levels": scale.levels, "default_rating": scale.default_rating },
            "competencies": competencies.into_iter().map(|node| json!({
                "id": node.id,
                "parent_id": node.parent_id,
                "id_number": node.id_number,
                "short_name": node.short_name,
                "description": node.description,
            })).collect::<Vec<_>>(),
        }));
    }

    Ok(Json(json!({ "data": data })))
}

#[laravel::query]
pub struct PlanFilters {
    user_id: Option<i64>,
    status: Option<PlanStatus>,
}

pub async fn plans_index(client: ApiClient, Query(filters): Query<PlanFilters>) -> ApiResult<Json<Value>> {
    client.require("competencies:read")?;
    let mut query = LearningPlan::query().filter(LearningPlan::organization_id.eq(client.organization_id));
    if let Some(user_id) = filters.user_id {
        query = query.filter(LearningPlan::user_id.eq(user_id));
    }
    if let Some(status) = filters.status {
        query = query.filter(LearningPlan::status.eq(status));
    }
    let plans = query.order_by(LearningPlan::id.desc()).limit(500).get().await?;

    let mut data = Vec::with_capacity(plans.len());
    for plan in plans {
        let (proficient, total) = learning_plans::progress(&plan).await?;
        let competency_ids = learning_plans::plan_competencies(plan.id).await?;
        data.push(json!({
            "id": plan.id,
            "user_id": plan.user_id,
            "template_id": plan.template_id,
            "name": plan.name,
            "status": plan.status,
            "due_at": plan.due_at,
            "completed_at": plan.completed_at,
            "competency_ids": competency_ids,
            "progress": { "proficient": proficient, "total": total },
        }));
    }

    Ok(Json(json!({ "data": data })))
}

async fn member(client: &ApiClient, user_id: i64) -> ApiResult<()> {
    let organization_id = client.organization_id;
    let is_member = OrganizationMembership::find_for(organization_id, user_id)
        .await?
        .is_some()
        || db::query!(
            "SELECT EXISTS (SELECT 1 FROM enrollments e JOIN courses c ON c.id = e.course_id
                            WHERE e.user_id = {user_id} AND c.organization_id = {organization_id})"
        )
        .scalar::<bool>()
        .await?
        .unwrap_or(false);

    if is_member {
        Ok(())
    } else {
        Err(ApiError::not_found("User"))
    }
}
