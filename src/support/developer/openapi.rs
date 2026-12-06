use serde_json::{Value, json};

use crate::support::developer::{EVENT_TYPES, SCOPES};

/// The OpenAPI 3.1 description of `/api/v1`, the source of truth for the docs page and SDK.
pub fn document() -> Value {
    let base = format!("{}/api/v1", laravel::config().app.url.trim_end_matches('/'));
    let scopes: serde_json::Map<String, Value> = SCOPES
        .iter()
        .map(|(scope, description)| ((*scope).to_owned(), Value::from(*description)))
        .collect();

    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Athenemy API",
            "version": "1.0.0",
            "summary": "Organisation-scoped REST API for courses, enrolments, progress, certificates, portal, and webhooks.",
            "description": "Authenticate with an organisation API key as a Bearer token. Every key belongs to one organisation; resources outside it return 404. Errors use `{ \"error\": { \"code\", \"message\", \"request_id\" } }` and every response carries `X-Request-Id`. Lists use cursor pagination: pass `page_info.next_cursor` back as `cursor`.",
        },
        "servers": [{ "url": base }],
        "security": [{ "bearerAuth": [] }],
        "tags": [
            { "name": "Account" }, { "name": "Courses" }, { "name": "Enrollments" }, { "name": "Progress" },
            { "name": "Certificates" }, { "name": "Portal" }, { "name": "Webhooks" },
        ],
        "paths": {
            "/me": {
                "get": op("Account", "getMe", "The key's organisation and scopes", None, &[], json!({ "200": ok_ref("Me") })),
            },
            "/courses": {
                "get": op("Courses", "listCourses", "List courses", Some("courses:read"),
                    &[limit(), cursor(), query("status", "Filter by status", json!({ "type": "string", "enum": ["draft", "published", "archived"] }))],
                    json!({ "200": list_ref("Course") })),
            },
            "/courses/{id}": {
                "get": op("Courses", "getCourse", "Get a course with its sections and lessons", Some("courses:read"),
                    &[path_id("id")], json!({ "200": ok_ref("CourseDetail"), "404": error_ref() })),
            },
            "/enrollments": {
                "get": op("Enrollments", "listEnrollments", "List enrolments", Some("enrollments:read"),
                    &[limit(), cursor(), query("user_id", "Filter by learner", int()), query("course_id", "Filter by course", int()),
                      query("status", "Filter by status", json!({ "type": "string", "enum": ["active", "completed", "suspended", "refunded", "cancelled"] }))],
                    json!({ "200": list_ref("Enrollment") })),
                "post": {
                    "tags": ["Enrollments"],
                    "operationId": "createEnrollment",
                    "summary": "Enrol an organisation member in a course (idempotent)",
                    "security": [{ "bearerAuth": ["enrollments:write"] }],
                    "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/EnrollmentInput" } } } },
                    "responses": { "201": ok_ref("Enrollment"), "200": ok_ref("Enrollment"), "404": error_ref(), "422": error_ref() },
                },
            },
            "/enrollments/{id}": {
                "delete": op("Enrollments", "cancelEnrollment", "Cancel an enrolment", Some("enrollments:write"),
                    &[path_id("id")], json!({ "200": { "description": "Cancelled" }, "404": error_ref() })),
            },
            "/progress": {
                "get": op("Progress", "getProgress", "A learner's progress in a course", Some("progress:read"),
                    &[required_query("user_id", int()), required_query("course_id", int())],
                    json!({ "200": ok_ref("Progress"), "404": error_ref() })),
            },
            "/certificates": {
                "get": op("Certificates", "listCertificates", "List certificates", Some("certificates:read"),
                    &[limit(), cursor(), query("user_id", "Filter by learner", int()), query("course_id", "Filter by course", int())],
                    json!({ "200": list_ref("Certificate") })),
            },
            "/certificates/{number}/verify": {
                "get": op("Certificates", "verifyCertificate", "Verify a certificate by number", Some("certificates:read"),
                    &[json!({ "name": "number", "in": "path", "required": true, "schema": { "type": "string" } })],
                    json!({ "200": ok_ref("Certificate"), "404": error_ref() })),
            },
            "/portal": {
                "get": op("Portal", "getPortal", "The published portal, pages, and catalogue", Some("portal:read"), &[],
                    json!({ "200": ok_ref("Portal"), "404": error_ref() })),
            },
            "/webhook-endpoints": {
                "get": op("Webhooks", "listWebhookEndpoints", "List webhook endpoints", Some("webhooks:write"), &[],
                    json!({ "200": { "description": "OK", "content": { "application/json": { "schema": { "type": "object", "properties": { "data": { "type": "array", "items": { "$ref": "#/components/schemas/WebhookEndpoint" } } } } } } } })),
                "post": {
                    "tags": ["Webhooks"],
                    "operationId": "createWebhookEndpoint",
                    "summary": "Create an endpoint. The response includes `signing_secret` once.",
                    "security": [{ "bearerAuth": ["webhooks:write"] }],
                    "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/WebhookEndpointInput" } } } },
                    "responses": { "201": ok_ref("WebhookEndpointWithSecret"), "422": error_ref() },
                },
            },
            "/webhook-endpoints/{id}": {
                "get": op("Webhooks", "getWebhookEndpoint", "Get an endpoint", Some("webhooks:write"), &[path_id("id")],
                    json!({ "200": ok_ref("WebhookEndpoint"), "404": error_ref() })),
                "put": {
                    "tags": ["Webhooks"],
                    "operationId": "updateWebhookEndpoint",
                    "summary": "Update an endpoint",
                    "security": [{ "bearerAuth": ["webhooks:write"] }],
                    "parameters": [path_id("id")],
                    "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/WebhookEndpointInput" } } } },
                    "responses": { "200": ok_ref("WebhookEndpoint"), "404": error_ref(), "422": error_ref() },
                },
                "delete": op("Webhooks", "deleteWebhookEndpoint", "Delete an endpoint", Some("webhooks:write"), &[path_id("id")],
                    json!({ "204": { "description": "Deleted" }, "404": error_ref() })),
            },
        },
        "webhooks": {
            "learningEvent": {
                "post": {
                    "summary": "An event your endpoint subscribed to",
                    "description": "Verify `Athenemy-Signature` (`t=<unix>,v1=<hex>`): compute HMAC-SHA256 of `<t>.<raw body>` with the endpoint's signing secret, compare in constant time, and reject timestamps older than five minutes. Failed deliveries retry with exponential backoff for up to 8 attempts.",
                    "parameters": [
                        { "name": "Athenemy-Signature", "in": "header", "required": true, "schema": { "type": "string", "example": "t=1765065600,v1=5f2b…" } },
                        { "name": "Athenemy-Event", "in": "header", "required": true, "schema": { "type": "string", "enum": EVENT_TYPES } },
                        { "name": "Athenemy-Delivery", "in": "header", "required": true, "schema": { "type": "string" } },
                    ],
                    "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/WebhookEvent" } } } },
                    "responses": { "2XX": { "description": "Acknowledge receipt with any 2xx status" } },
                },
            },
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "ath_live_…",
                    "description": format!("Organisation API key. Scopes: {}", scopes.keys().cloned().collect::<Vec<_>>().join(", ")),
                },
            },
            "schemas": schemas(),
        },
        "x-scopes": scopes,
        "x-event-types": EVENT_TYPES,
    })
}

fn schemas() -> Value {
    let user_ref = json!({ "type": "object", "properties": { "id": int(), "name": string(), "email": string() } });
    let course_ref = json!({ "type": "object", "properties": { "id": int(), "title": string(), "slug": string() } });
    let timestamp = json!({ "type": ["string", "null"], "format": "date-time" });

    json!({
        "Error": {
            "type": "object",
            "required": ["error"],
            "properties": { "error": { "type": "object", "required": ["code", "message", "request_id"], "properties": {
                "code": { "type": "string", "examples": ["authentication_required", "permission_denied", "not_found", "invalid_request", "rate_limited"] },
                "message": string(),
                "request_id": string(),
                "fields": { "type": "object", "additionalProperties": { "type": "array", "items": string() } },
            } } },
        },
        "PageInfo": { "type": "object", "properties": { "has_more": { "type": "boolean" }, "next_cursor": { "type": ["string", "null"] } } },
        "Me": { "type": "object", "properties": {
            "api_key": { "type": "object", "properties": { "id": int(), "scopes": { "type": "array", "items": string() } } },
            "organization": { "type": "object", "properties": { "id": int(), "name": string(), "slug": string(), "support_email": { "type": ["string", "null"] } } },
        } },
        "Course": { "type": "object", "properties": {
            "id": int(), "title": string(), "slug": string(), "subtitle": { "type": ["string", "null"] },
            "status": { "type": "string", "enum": ["draft", "published", "archived"] },
            "visibility": { "type": "string", "enum": ["public", "organization", "hidden"] },
            "price_cents": int(), "currency": string(), "level": string(), "duration_minutes": int(),
            "required_for_members": { "type": "boolean" }, "published_at": timestamp, "updated_at": timestamp,
        } },
        "CourseDetail": { "allOf": [{ "$ref": "#/components/schemas/Course" }, { "type": "object", "properties": {
            "sections": { "type": "array", "items": { "type": "object", "properties": {
                "id": int(), "title": string(), "position": int(),
                "lessons": { "type": "array", "items": { "type": "object", "properties": { "id": int(), "title": string(), "slug": string(), "position": int() } } },
            } } },
        } }] },
        "Enrollment": { "type": "object", "properties": {
            "id": int(), "user": user_ref, "course": course_ref,
            "status": { "type": "string", "enum": ["active", "completed", "suspended", "refunded", "cancelled"] },
            "method": string(), "due_at": timestamp, "completed_at": timestamp, "created_at": timestamp,
        } },
        "EnrollmentInput": {
            "type": "object",
            "required": ["course_id"],
            "description": "Provide either `user_id` or `email` of an existing organisation member.",
            "properties": { "course_id": int(), "user_id": int(), "email": { "type": "string", "format": "email" } },
        },
        "Progress": { "type": "object", "properties": {
            "user_id": int(), "course_id": int(), "enrollment_status": string(), "lessons_total": int(),
            "lessons_completed": int(), "percent_complete": int(), "completed_at": timestamp,
            "lessons": { "type": "array", "items": { "type": "object", "properties": {
                "lesson_id": int(), "title": string(), "completed_at": timestamp, "last_seen_at": timestamp,
            } } },
        } },
        "Certificate": { "type": "object", "properties": {
            "id": int(), "certificate_number": string(), "user": user_ref, "course": course_ref,
            "issued_at": timestamp, "revoked_at": timestamp, "valid": { "type": "boolean" },
        } },
        "Portal": { "type": "object", "properties": {
            "status": string(), "logo_url": { "type": ["string", "null"] }, "primary_color": string(), "accent_color": string(),
            "custom_domain": { "type": ["string", "null"] }, "nav_links": { "type": "array" }, "footer_links": { "type": "array" },
            "published_at": timestamp,
            "pages": { "type": "array", "items": { "type": "object", "properties": { "slug": string(), "type": string(), "title": string(), "published_at": timestamp } } },
            "courses": { "type": "array", "items": { "$ref": "#/components/schemas/Course" } },
        } },
        "WebhookEndpoint": { "type": "object", "properties": {
            "id": int(), "url": { "type": "string", "format": "uri" }, "description": { "type": ["string", "null"] },
            "event_types": { "type": "array", "items": { "type": "string", "enum": EVENT_TYPES }, "description": "Empty means every event." },
            "active": { "type": "boolean" }, "secret_hint": { "type": ["string", "null"] },
            "last_delivery_at": timestamp, "created_at": timestamp,
        } },
        "WebhookEndpointWithSecret": { "allOf": [{ "$ref": "#/components/schemas/WebhookEndpoint" }, { "type": "object", "properties": {
            "signing_secret": { "type": "string", "description": "Shown once. Store it to verify signatures." },
        } }] },
        "WebhookEndpointInput": { "type": "object", "required": ["url"], "properties": {
            "url": { "type": "string", "format": "uri", "description": "Public HTTPS URL on port 443." },
            "description": string(),
            "event_types": { "type": "array", "items": { "type": "string", "enum": EVENT_TYPES } },
            "active": { "type": "boolean" },
        } },
        "WebhookEvent": { "type": "object", "properties": {
            "id": string(), "type": { "type": "string", "enum": EVENT_TYPES }, "api_version": string(),
            "created_at": string(), "organization_id": int(), "data": { "type": "object" },
        } },
    })
}

fn op(tag: &str, id: &str, summary: &str, scope: Option<&str>, parameters: &[Value], responses: Value) -> Value {
    let mut responses = responses;
    if let Some(map) = responses.as_object_mut() {
        map.insert("401".into(), error_ref());
        if scope.is_some() {
            map.insert("403".into(), error_ref());
        }
        map.insert("429".into(), error_ref());
    }

    json!({
        "tags": [tag],
        "operationId": id,
        "summary": summary,
        "security": [{ "bearerAuth": scope.map(|scope| vec![scope]).unwrap_or_default() }],
        "parameters": parameters,
        "responses": responses,
    })
}

fn ok_ref(schema: &str) -> Value {
    json!({ "description": "OK", "content": { "application/json": { "schema": {
        "type": "object", "properties": { "data": { "$ref": format!("#/components/schemas/{schema}") } },
    } } } })
}

fn list_ref(schema: &str) -> Value {
    json!({ "description": "OK", "content": { "application/json": { "schema": {
        "type": "object",
        "properties": {
            "data": { "type": "array", "items": { "$ref": format!("#/components/schemas/{schema}") } },
            "page_info": { "$ref": "#/components/schemas/PageInfo" },
        },
    } } } })
}

fn error_ref() -> Value {
    json!({ "description": "Error", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } })
}

fn limit() -> Value {
    json!({ "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 } })
}

fn cursor() -> Value {
    json!({ "name": "cursor", "in": "query", "description": "`page_info.next_cursor` from the previous page", "schema": { "type": "string" } })
}

fn query(name: &str, description: &str, schema: Value) -> Value {
    json!({ "name": name, "in": "query", "description": description, "schema": schema })
}

fn required_query(name: &str, schema: Value) -> Value {
    json!({ "name": name, "in": "query", "required": true, "schema": schema })
}

fn path_id(name: &str) -> Value {
    json!({ "name": name, "in": "path", "required": true, "schema": int() })
}

fn int() -> Value {
    json!({ "type": "integer" })
}

fn string() -> Value {
    json!({ "type": "string" })
}
