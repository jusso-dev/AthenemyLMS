//! `/api/v1` read endpoints for collaborative activities.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::collaboration::{self, choice, glossary};
use crate::models::{ChoiceAnswer, CollaborativeActivity, Course, GlossaryEntry};
use crate::support::developer::api::{ApiClient, ApiError, ApiResult};

#[laravel::query]
pub struct ActivityFilters {
    pub kind: Option<String>,
}

/// `GET /api/v1/courses/{id}/activities`
pub async fn index(
    client: ApiClient,
    Params(id): Params<i64>,
    Query(filters): Query<ActivityFilters>,
) -> ApiResult<Json<Value>> {
    client.require("activities:read")?;
    let course = organization_course(&client, id).await?;
    let mut query = CollaborativeActivity::query().filter(CollaborativeActivity::course_id.eq(course.id));
    if let Some(kind) = filters
        .kind
        .filter(|kind| collaboration::KINDS.contains(&kind.as_str()))
    {
        query = query.filter(CollaborativeActivity::kind.eq(kind));
    }
    let activities = query
        .order_by(CollaborativeActivity::section_id)
        .order_by(CollaborativeActivity::position)
        .order_by(CollaborativeActivity::id)
        .get()
        .await?;
    let base = laravel::config().app.url.trim_end_matches('/').to_owned();

    Ok(Json(json!({
        "data": activities.iter().map(|activity| json!({
            "id": activity.id,
            "course_id": activity.course_id,
            "section_id": activity.section_id,
            "kind": activity.kind,
            "title": activity.title,
            "opens_at": activity.opens_at,
            "closes_at": activity.closes_at,
            "phase": (activity.kind == "workshop").then(|| collaboration::workshop::settings(activity).phase),
            "grade_item_ids": activity.assessment_id.into_iter().chain(activity.secondary_assessment_id).collect::<Vec<_>>(),
            "url": format!("{base}{}", collaboration::learner_url(&course, activity)),
        })).collect::<Vec<_>>(),
    })))
}

/// `GET /api/v1/activities/{id}/glossary-entries`
pub async fn glossary_entries(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("activities:read")?;
    let activity = organization_activity(&client, id, "glossary").await?;
    let entries = GlossaryEntry::query()
        .filter(GlossaryEntry::activity_id.eq(activity.id) & GlossaryEntry::approved.eq(true))
        .order_by(GlossaryEntry::concept)
        .order_by(GlossaryEntry::id)
        .get()
        .await?;
    let categories: std::collections::HashMap<i64, String> = glossary::categories(activity.id)
        .await?
        .into_iter()
        .map(|category| (category.id, category.name))
        .collect();

    Ok(Json(json!({
        "data": entries.iter().map(|entry| json!({
            "id": entry.id,
            "concept": entry.concept,
            "definition": entry.definition,
            "aliases": entry.alias_list(),
            "categories": entry.category_list().iter().filter_map(|id| categories.get(id)).collect::<Vec<_>>(),
            "created_at": entry.created_at,
        })).collect::<Vec<_>>(),
    })))
}

/// `GET /api/v1/activities/{id}/choice-results` — counts only, so anonymous choices stay anonymous.
pub async fn choice_results(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("activities:read")?;
    let activity = organization_activity(&client, id, "choice").await?;
    let options = choice::options(activity.id).await?;
    let answers = ChoiceAnswer::query()
        .filter(ChoiceAnswer::activity_id.eq(activity.id))
        .pluck(ChoiceAnswer::option_id)
        .await?;

    Ok(Json(json!({
        "data": options.iter().map(|option| json!({
            "option_id": option.id,
            "text": option.text,
            "answers": answers.iter().filter(|id| **id == option.id).count(),
            "max_answers": option.max_answers,
        })).collect::<Vec<_>>(),
    })))
}

async fn organization_course(client: &ApiClient, id: i64) -> ApiResult<Course> {
    Course::query()
        .filter(Course::id.eq(id) & Course::organization_id.eq(client.organization_id))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Course"))
}

async fn organization_activity(client: &ApiClient, id: i64, kind: &str) -> ApiResult<CollaborativeActivity> {
    let activity = CollaborativeActivity::query()
        .filter(CollaborativeActivity::id.eq(id) & CollaborativeActivity::kind.eq(kind))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Activity"))?;
    organization_course(client, activity.course_id)
        .await
        .map_err(|_| ApiError::not_found("Activity"))?;
    Ok(activity)
}
