use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::activities::availability::Restriction;
use crate::actions::activities::completion::Rule;
use crate::actions::activities::criteria::Criteria;
use crate::actions::activities::{self, outline};
use crate::models::{Course, CourseSection};
use crate::support::developer::api::{ApiClient, ApiError, ApiResult};

/// `GET /api/v1/courses/{id}/outline`: every section and activity in order, with completion
/// rules, restrictions and the course's completion criteria.
pub async fn show(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("courses:read")?;
    let course = Course::query()
        .filter(Course::id.eq(id) & Course::organization_id.eq(client.organization_id))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Course"))?;

    let modules = outline::modules(course.id).await?;
    let summaries = outline::summaries(course.id, &modules).await?;
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .get()
        .await?;

    let sections: Vec<Value> = sections
        .iter()
        .map(|section| {
            let items: Vec<Value> = modules
                .iter()
                .filter(|module| module.section_id == section.id)
                .map(|module| {
                    let summary = summaries.get(&module.id).cloned().unwrap_or_default();
                    json!({
                        "id": module.id,
                        "kind": module.kind,
                        "kind_label": activities::kind(&module.kind).map(|kind| kind.label),
                        "ref_id": module.ref_id,
                        "title": summary.title,
                        "position": module.position,
                        "visible": module.visible && !summary.hidden,
                        "indent": module.indent,
                        "available_from": module.available_from,
                        "available_until": module.available_until,
                        "completion": Rule::of(module),
                        "completion_expected_at": module.completion_expected_at,
                        "restrictions": Restriction::parse(module.restrictions.as_ref()),
                        "group_mode": module.group_mode,
                    })
                })
                .collect();
            json!({
                "id": section.id,
                "title": section.title,
                "summary": section.summary,
                "position": section.position,
                "visible": section.visible,
                "restrictions": Restriction::parse(section.restrictions.as_ref()),
                "activities": items,
            })
        })
        .collect();

    Ok(Json(json!({
        "data": {
            "id": course.id,
            "title": course.title,
            "slug": course.slug,
            "format": course.format,
            "group_mode": course.group_mode,
            "completion_criteria": Criteria::of(&course),
            "sections": sections,
        }
    })))
}
