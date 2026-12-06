use laravel::http::{Next, Request, Response, StatusCode, middleware};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::developer::api_logs::{self, Entry};
use crate::models::{ApiIdempotencyKey, ApiKey};
use crate::support::developer::hash_key;

/// The authenticated key for a `/api/v1` request, placed in request extensions by [`authenticate`].
#[derive(Clone, Debug)]
pub struct ApiClient {
    pub key_id: i64,
    pub organization_id: i64,
    pub scopes: Vec<String>,
}

impl ApiClient {
    pub fn require(&self, scope: &str) -> Result<(), ApiError> {
        if self.scopes.iter().any(|granted| granted == scope || granted == "*") {
            Ok(())
        } else {
            Err(ApiError::forbidden(format!("This API key requires the {scope} scope.")))
        }
    }
}

impl<S: Send + Sync> laravel::axum::extract::FromRequestParts<S> for ApiClient {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut laravel::axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<ApiClient>()
            .cloned()
            .ok_or_else(|| ApiError::unauthenticated("API authentication is required."))
    }
}

/// An API failure rendered as `{ "error": { code, message, request_id } }`.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub fields: Option<Value>,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            fields: None,
        }
    }

    pub fn unauthenticated(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "authentication_required", message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "permission_denied", message)
    }

    pub fn not_found(what: &str) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", format!("{what} not found."))
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid_request", message)
    }
}

impl From<laravel::Error> for ApiError {
    fn from(error: laravel::Error) -> Self {
        let status = error.status();
        if status.is_server_error() {
            laravel::report(error);
            return Self::new(status, "internal_error", "The request could not be completed.");
        }
        let fields = error
            .downcast_ref::<InvalidInput>()
            .and_then(|invalid| serde_json::to_value(invalid).ok());
        Self {
            fields,
            ..Self::new(status, code_for(status), error.to_string())
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut error = json!({ "code": self.code, "message": self.message });
        if let Some(fields) = self.fields {
            error["fields"] = fields;
        }
        (self.status, Json(json!({ "error": error }))).into_response()
    }
}

impl laravel::axum::response::IntoResponse for ApiError {
    fn into_response(self) -> laravel::axum::response::Response {
        IntoResponse::into_response(self).into_http()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// A list response with cursor pagination metadata.
#[derive(Serialize)]
pub struct Page<T: Serialize> {
    pub data: Vec<T>,
    pub page_info: PageInfo,
}

#[derive(Serialize)]
pub struct PageInfo {
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

#[laravel::query]
pub struct PageQuery {
    #[default = 25]
    #[validate(min_value(1), max_value(100))]
    pub limit: u32,
    pub cursor: Option<i64>,
}

impl PageQuery {
    pub fn take(&self) -> u64 {
        u64::from(self.limit.clamp(1, 100))
    }
}

/// Builds a page from `take + 1` rows ordered by descending id; the cursor is the last id returned.
pub fn page<M, T: Serialize>(mut rows: Vec<M>, take: u64, id: impl Fn(&M) -> i64, map: impl Fn(M) -> T) -> Page<T> {
    let has_more = rows.len() as u64 > take;
    rows.truncate(take as usize);
    let next_cursor = if has_more {
        rows.last().map(|row| id(row).to_string())
    } else {
        None
    };

    Page {
        data: rows.into_iter().map(map).collect(),
        page_info: PageInfo { has_more, next_cursor },
    }
}

/// Bearer-key authentication, per-key rate limiting, and the JSON error envelope for `/api/v1`.
#[middleware]
pub async fn authenticate(mut request: Request, next: Next) -> Response {
    let request_id = request.id().unwrap_or_default().to_owned();

    let client = match resolve(&request).await {
        Ok(client) => client,
        Err(error) => return envelope(error.into_response(), &request_id).await,
    };

    let quota = match rate_limit::attempt(
        &format!("api-key:{}", client.0.key_id),
        Limit::per_minute(client.1.max(1) as u32),
    )
    .await
    {
        Ok(Ok(quota)) => quota,
        Ok(Err(limited)) => {
            let seconds = limited.retry_after().as_secs().max(1);
            let response = ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many requests for this API key.",
            )
            .into_response()
            .with_header("retry-after", seconds.to_string())
            .with_header("x-ratelimit-limit", limited.limit().to_string())
            .with_header("x-ratelimit-remaining", "0");
            return envelope(response, &request_id).await;
        }
        Err(error) => return envelope(ApiError::from(error).into_response(), &request_id).await,
    };

    let started = std::time::Instant::now();
    let (method, path) = (request.method().to_string(), request.path().to_owned());
    let client = client.0;
    request.extensions_mut().insert(client.clone());

    let (response, replayed) = match idempotent(request, next, &client).await {
        Ok(result) => result,
        Err(error) => (error.into_response(), false),
    };
    let response = response
        .with_header("x-ratelimit-limit", quota.limit().to_string())
        .with_header("x-ratelimit-remaining", quota.remaining().to_string());
    let response = envelope(response, &request_id).await;

    let logged = api_logs::record(Entry {
        organization_id: client.organization_id,
        api_key_id: client.key_id,
        method: &method,
        path: &path,
        status: response.status().as_u16(),
        duration_ms: i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX),
        request_id: &request_id,
        idempotent_replay: replayed,
    })
    .await;
    if let Err(error) = logged {
        laravel::report(error);
    }

    response
}

const IDEMPOTENCY_HOURS: i64 = 24;
const MAX_STORED_RESPONSE: usize = 256 * 1024;

/// Honours `Idempotency-Key` on `POST`: the first request's response is stored for 24 hours and
/// replayed for the same key and body; a different body (or method/path) under the same key is a
/// `409`, and a retry while the first request is still running is a `409` too.
async fn idempotent(request: Request, next: Next, client: &ApiClient) -> ApiResult<(Response, bool)> {
    let key = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_owned);
    let Some(key) = key.filter(|_| request.method() == laravel::http::Method::POST) else {
        return Ok((next.run(request).await, false));
    };
    if key.len() > 255 {
        return Err(ApiError::invalid("Idempotency-Key must be at most 255 characters."));
    }

    let http = request.into_http();
    let (parts, body) = http.into_parts();
    let bytes = laravel::axum::body::to_bytes(body, 2 * 1024 * 1024)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "invalid_request",
                "The request body is too large.",
            )
        })?;
    let path = parts.uri.path().to_owned();
    let fingerprint = hash_key(&format!("POST {path}\n{}", String::from_utf8_lossy(&bytes)));
    let request = Request::from_http(laravel::axum::http::Request::from_parts(
        parts,
        laravel::axum::body::Body::from(bytes),
    ));

    let (api_key_id, now) = (client.key_id, laravel::now().timestamp());
    let expires_at = (laravel::now() + IDEMPOTENCY_HOURS.hours()).timestamp();
    laravel::db::query!(
        "DELETE FROM api_idempotency_keys WHERE api_key_id = {api_key_id} AND key = {key} AND expires_at <= {now}"
    )
    .delete()
    .await?;
    let claimed = laravel::db::query!(
        "INSERT INTO api_idempotency_keys (api_key_id, key, method, path, request_hash, expires_at, created_at)
         VALUES ({api_key_id}, {key}, 'POST', {path}, {fingerprint}, {expires_at}, {now})
         ON CONFLICT (api_key_id, key) DO NOTHING
         RETURNING id"
    )
    .insert_returning_id()
    .await?;

    let Some(record_id) = claimed else {
        let existing = ApiIdempotencyKey::query()
            .filter(ApiIdempotencyKey::api_key_id.eq(api_key_id))
            .filter(ApiIdempotencyKey::key.eq(key.as_str()))
            .first()
            .await?
            .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "idempotency_conflict", "Retry the request."))?;
        if existing.request_hash != fingerprint {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "idempotency_key_reused",
                "This Idempotency-Key was already used with a different request body.",
            ));
        }
        let (Some(status), Some(body)) = (existing.status, existing.response_body) else {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "idempotency_in_progress",
                "A request with this Idempotency-Key is still being processed.",
            ));
        };
        let status = StatusCode::from_u16(u16::try_from(status).unwrap_or(500)).unwrap_or(StatusCode::OK);
        let response = laravel::axum::http::Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .header("idempotent-replayed", "true")
            .body(laravel::axum::body::Body::from(body))
            .map_err(|error| ApiError::from(laravel::Error::from(error)))?;
        return Ok((Response::from_http(response), true));
    };

    let response = next.run(request).await;
    let status = response.status();
    if status.is_server_error() {
        laravel::db::query!("DELETE FROM api_idempotency_keys WHERE id = {record_id}")
            .delete()
            .await?;
        return Ok((response, false));
    }

    let (parts, body) = response.into_http().into_parts();
    let bytes = laravel::axum::body::to_bytes(body, MAX_STORED_RESPONSE)
        .await
        .unwrap_or_default();
    let stored = String::from_utf8_lossy(&bytes).into_owned();
    let code = i32::from(status.as_u16());
    laravel::db::query!(
        "UPDATE api_idempotency_keys SET status = {code}, response_body = {stored} WHERE id = {record_id}"
    )
    .update()
    .await?;

    Ok((
        Response::from_http(laravel::axum::http::Response::from_parts(
            parts,
            laravel::axum::body::Body::from(bytes),
        )),
        false,
    ))
}

async fn resolve(request: &Request) -> ApiResult<(ApiClient, i32)> {
    let Some(raw) = request.bearer_token() else {
        return Err(ApiError::unauthenticated("Provide an API key as a Bearer token."));
    };

    let mut key = ApiKey::query()
        .filter(ApiKey::key_hash.eq(hash_key(raw)))
        .first()
        .await?
        .ok_or_else(|| ApiError::unauthenticated("The API key is invalid."))?;

    if key.revoked_at.is_some() {
        return Err(ApiError::unauthenticated("The API key has been revoked."));
    }
    if key
        .expires_at
        .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    {
        return Err(ApiError::unauthenticated("The API key has expired."));
    }

    let stale = key
        .last_used_at
        .is_none_or(|used| laravel::now().timestamp().diff_in_seconds(&used).abs() >= 60);
    if stale {
        update!(key {
            last_used_at: laravel::now()
        })
        .await?;
    }

    let scopes = key
        .scopes
        .as_array()
        .map(|scopes| {
            scopes
                .iter()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();

    Ok((
        ApiClient {
            key_id: key.id,
            organization_id: key.organization_id,
            scopes,
        },
        key.rate_limit_per_minute,
    ))
}

/// Rewrites any error body into the envelope and stamps the request id on it.
async fn envelope(response: Response, request_id: &str) -> Response {
    let status = response.status();
    let response = response.with_header("x-request-id", request_id.to_owned());
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }

    let headers = response.headers().clone();
    let body = laravel::axum::body::to_bytes(response.into_http().into_body(), 1024 * 1024)
        .await
        .unwrap_or_default();
    let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);

    let error = if let Some(error) = parsed.get("error").filter(|error| error.is_object()) {
        let mut error = error.clone();
        error["request_id"] = Value::from(request_id);
        error
    } else {
        let mut error = json!({
            "code": code_for(status),
            "message": parsed
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("Request failed")),
            "request_id": request_id,
        });
        if let Some(fields) = parsed.get("errors") {
            error["fields"] = fields.clone();
        }
        error
    };

    let mut rebuilt = (status, Json(json!({ "error": error }))).into_response();
    for (name, value) in &headers {
        if name != "content-type" && name != "content-length" {
            rebuilt.headers_mut().insert(name.clone(), value.clone());
        }
    }
    rebuilt
}

fn code_for(status: StatusCode) -> &'static str {
    match status.as_u16() {
        400 => "bad_request",
        401 => "authentication_required",
        403 => "permission_denied",
        404 => "not_found",
        405 => "method_not_allowed",
        409 => "conflict",
        422 => "invalid_request",
        429 => "rate_limited",
        500..=599 => "internal_error",
        _ => "request_error",
    }
}
