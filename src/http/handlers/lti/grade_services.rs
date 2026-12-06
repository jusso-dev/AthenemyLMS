use laravel::prelude::*;
use serde_json::{Value, json};

use super::service_client;
use crate::actions::lti::{self, SCOPE_LINEITEM, SCOPE_LINEITEM_READONLY, SCOPE_RESULT_READONLY, SCOPE_SCORE};
use crate::models::{Course, LtiLineItem, LtiTool};
use crate::support::developer::api::{ApiError, ApiResult};

const LINE_ITEM_TYPE: &str = "application/vnd.ims.lis.v2.lineitem+json";
const LINE_ITEMS_TYPE: &str = "application/vnd.ims.lis.v2.lineitemcontainer+json";
const RESULTS_TYPE: &str = "application/vnd.ims.lis.v2.resultcontainer+json";

pub async fn index(Params(course_id): Params<i64>, request: Request) -> ApiResult<Response> {
    let course = context(course_id).await?;
    let tool = service_client(&request, &course, &[SCOPE_LINEITEM_READONLY, SCOPE_LINEITEM]).await?;
    let items = LtiLineItem::query()
        .filter(LtiLineItem::course_id.eq(course.id) & LtiLineItem::lti_tool_id.eq(tool.id))
        .order_by(LtiLineItem::id)
        .get()
        .await?;
    let body: Vec<Value> = items.iter().map(|item| lti::line_item_json(&course, item)).collect();

    Ok(Json(body).with_header("content-type", LINE_ITEMS_TYPE).into_response())
}

pub async fn store(Params(course_id): Params<i64>, request: Request) -> ApiResult<Response> {
    let course = context(course_id).await?;
    let tool = service_client(&request, &course, &[SCOPE_LINEITEM]).await?;
    let body: Value = request
        .json()
        .map_err(|_| ApiError::invalid("The body must be a line item."))?;
    let label = body["label"].as_str().map(str::trim).filter(|label| !label.is_empty());
    let (Some(label), Some(maximum)) = (label, body["scoreMaximum"].as_f64()) else {
        return Err(ApiError::invalid("label and scoreMaximum are required."));
    };
    if maximum <= 0.0 {
        return Err(ApiError::invalid("scoreMaximum must be positive."));
    }

    let item = lti::line_item(
        &tool,
        &course,
        None,
        label,
        maximum,
        body["resourceId"].as_str(),
        body["tag"].as_str(),
    )
    .await?;

    Ok((StatusCode::CREATED, Json(lti::line_item_json(&course, &item)))
        .with_header("content-type", LINE_ITEM_TYPE)
        .into_response())
}

pub async fn show(Params((course_id, item_id)): Params<(i64, i64)>, request: Request) -> ApiResult<Response> {
    let course = context(course_id).await?;
    let lti_line_item = line_item(item_id).await?;
    let tool = service_client(&request, &course, &[SCOPE_LINEITEM_READONLY, SCOPE_LINEITEM]).await?;
    owned(&tool, &course, &lti_line_item)?;

    Ok(Json(lti::line_item_json(&course, &lti_line_item))
        .with_header("content-type", LINE_ITEM_TYPE)
        .into_response())
}

/// `POST .../lineitems/{id}/scores` — the tool publishes a learner's score.
pub async fn scores(Params((course_id, item_id)): Params<(i64, i64)>, request: Request) -> ApiResult<StatusCode> {
    let course = context(course_id).await?;
    let lti_line_item = line_item(item_id).await?;
    let tool = service_client(&request, &course, &[SCOPE_SCORE]).await?;
    owned(&tool, &course, &lti_line_item)?;
    let score: Value = request
        .json()
        .map_err(|_| ApiError::invalid("The body must be a score."))?;

    lti::record_score(&lti_line_item, &course, &score).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn results(Params((course_id, item_id)): Params<(i64, i64)>, request: Request) -> ApiResult<Response> {
    let course = context(course_id).await?;
    let lti_line_item = line_item(item_id).await?;
    let tool = service_client(&request, &course, &[SCOPE_RESULT_READONLY]).await?;
    owned(&tool, &course, &lti_line_item)?;
    let line_item_url = lti::line_item_json(&course, &lti_line_item)["id"].clone();

    let results: Vec<Value> = lti::scores_for(&lti_line_item)
        .await?
        .iter()
        .map(|score| {
            json!({
                "id": format!("{}/results/{}", line_item_url.as_str().unwrap_or_default(), score.user_id),
                "scoreOf": line_item_url,
                "userId": score.user_id.to_string(),
                "resultScore": score.score_given,
                "resultMaximum": score.score_maximum,
                "comment": score.comment,
            })
        })
        .collect();

    Ok(Json(results).with_header("content-type", RESULTS_TYPE).into_response())
}

async fn context(course_id: i64) -> ApiResult<Course> {
    Course::find(course_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Context"))
}

async fn line_item(item_id: i64) -> ApiResult<LtiLineItem> {
    LtiLineItem::find(item_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Line item"))
}

fn owned(tool: &LtiTool, course: &Course, item: &LtiLineItem) -> ApiResult<()> {
    if item.course_id != course.id || item.lti_tool_id != tool.id {
        return Err(ApiError::not_found("Line item"));
    }
    Ok(())
}
