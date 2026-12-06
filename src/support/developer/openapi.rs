use serde_json::{Value, json};

use crate::support::developer::{EVENT_TYPES, SCOPES};

const WORKFLOW_STATES: [&str; 6] = [
    "not_marked",
    "in_marking",
    "ready_for_review",
    "in_review",
    "ready_for_release",
    "released",
];

/// The OpenAPI 3.1 description of `/api/v1`, the source of truth for the docs page and SDK.
pub fn document() -> Value {
    let base = format!("{}/api/v1", laravel::config().app.url.trim_end_matches('/'));
    let scopes: serde_json::Map<String, Value> = SCOPES
        .iter()
        .map(|(scope, description)| ((*scope).to_owned(), Value::from(*description)))
        .collect();

    let mut document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Athenemy API",
            "version": "1.0.0",
            "summary": "Organisation-scoped REST API for courses, enrolments, members, assessments, analytics, and webhooks.",
            "description": "Authenticate with an organisation API key as a Bearer token. Every key belongs to one organisation; resources outside it return 404. Errors use `{ \"error\": { \"code\", \"message\", \"request_id\" } }` and every response carries `X-Request-Id`. Lists use cursor pagination: pass `page_info.next_cursor` back as `cursor`. Send `Idempotency-Key` on any `POST` to make retries safe: the first response is stored for 24 hours and replayed (with `Idempotent-Replayed: true`) for the same key and body; reusing a key with a different body returns `409 idempotency_key_reused`.",
        },
        "servers": [{ "url": base }],
        "security": [{ "bearerAuth": [] }],
        "tags": [
            { "name": "Account" }, { "name": "Courses" }, { "name": "Enrollments" }, { "name": "Progress" },
            { "name": "Certificates" }, { "name": "Portal" }, { "name": "Members" }, { "name": "Assessments" },
            { "name": "Analytics" }, { "name": "Community" }, { "name": "Webhooks" }, { "name": "Recognition" },
            { "name": "Integrations" },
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
            "/courses/{id}/outline": {
                "get": op("Courses", "getCourseOutline", "Get a course's ordered activity outline with completion rules and restrictions", Some("courses:read"),
                    &[path_id("id")], json!({ "200": ok_ref("CourseOutline"), "404": error_ref() })),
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
                    "parameters": [idempotency_key()],
                    "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/EnrollmentInput" } } } },
                    "responses": { "201": ok_ref("Enrollment"), "200": ok_ref("Enrollment"), "404": error_ref(), "409": error_ref(), "422": error_ref() },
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
                    "parameters": [idempotency_key()],
                    "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/WebhookEndpointInput" } } } },
                    "responses": { "201": ok_ref("WebhookEndpointWithSecret"), "409": error_ref(), "422": error_ref() },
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
            "schemas": merged(schemas(), recognition_schemas()),
        },
        "x-scopes": scopes,
        "x-event-types": EVENT_TYPES,
    });

    if let (Some(paths), Value::Object(extra)) = (document["paths"].as_object_mut(), organization_paths()) {
        paths.extend(extra);
    }
    if let (Some(paths), Value::Object(extra)) = (document["paths"].as_object_mut(), collaboration_paths()) {
        paths.extend(extra);
    }
    if let (Some(schemas), Value::Object(extra)) = (
        document["components"]["schemas"].as_object_mut(),
        collaboration_schemas(),
    ) {
        schemas.extend(extra);
    }
    if let Some(tags) = document["tags"].as_array_mut() {
        tags.push(json!({ "name": "Activities" }));
    }
    document
}

/// Members, assessments, analytics, and community paths (split out to keep `json!` shallow).
fn organization_paths() -> Value {
    json!({
            "/members": {
            "get": op("Members", "listMembers", "List organisation members", Some("members:read"),
                &[limit(), cursor(), query("role", "Filter by role", role_schema())],
                json!({ "200": list_ref("Member") })),
        },
        "/members/{id}": {
            "patch": {
                "tags": ["Members"],
                "operationId": "updateMember",
                "summary": "Change a member's role (not to or from owner)",
                "security": [{ "bearerAuth": ["members:write"] }],
                "parameters": [path_id("id")],
                "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/MemberRoleInput" } } } },
                "responses": { "200": ok_ref("Member"), "403": error_ref(), "404": error_ref(), "422": error_ref() },
            },
            "delete": op("Members", "removeMember", "Remove a member (owners cannot be removed)", Some("members:write"), &[path_id("id")],
                json!({ "204": { "description": "Removed" }, "404": error_ref() })),
        },
        "/invitations": {
            "get": op("Members", "listInvitations", "List invitations", Some("members:read"), &[limit(), cursor()],
                json!({ "200": list_ref("Invitation") })),
            "post": {
                "tags": ["Members"],
                "operationId": "createInvitation",
                "summary": "Invite someone to the organisation by email",
                "security": [{ "bearerAuth": ["members:write"] }],
                "parameters": [idempotency_key()],
                "requestBody": { "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/InvitationInput" } } } },
                "responses": { "201": ok_ref("Invitation"), "403": error_ref(), "409": error_ref(), "422": error_ref() },
            },
        },
        "/assessments": {
            "get": op("Assessments", "listAssessments", "List assessments", Some("assessments:read"),
                &[limit(), cursor(), query("course_id", "Filter by course", int())],
                json!({ "200": list_ref("Assessment") })),
        },
        "/assessments/{id}": {
            "get": op("Assessments", "getAssessment", "Get an assessment with a grading summary", Some("assessments:read"), &[path_id("id")],
                json!({ "200": ok_ref("AssessmentDetail"), "404": error_ref() })),
        },
        "/assessments/{id}/submissions": {
            "get": op("Assessments", "listSubmissions", "Submissions and grades for an assessment", Some("assessments:read"),
                &[path_id("id"), limit(), cursor(), query("user_id", "Filter by learner", int()),
                  query("workflow_state", "Filter by marking workflow state", json!({ "type": "string", "enum": WORKFLOW_STATES }))],
                json!({ "200": list_ref("Submission"), "404": error_ref() })),
        },
        "/analytics/organization": {
            "get": op("Analytics", "getOrganizationAnalytics", "Organisation-wide learning and revenue summary", Some("analytics:read"), &[],
                json!({ "200": ok_ref("OrganizationAnalytics") })),
        },
        "/analytics/courses/{id}": {
            "get": op("Analytics", "getCourseAnalytics", "Learning and revenue summary for one course", Some("analytics:read"), &[path_id("id")],
                json!({ "200": ok_ref("CourseAnalytics"), "404": error_ref() })),
        },
        "/cohorts": {
            "get": op("Community", "listCohorts", "List cohorts", Some("cohorts:read"),
                &[query("course_id", "Filter by course", int())],
                json!({ "200": data_list("Cohort") })),
        },
        "/live-sessions": {
            "get": op("Community", "listLiveSessions", "List live sessions", Some("live_sessions:read"),
                &[query("course_id", "Filter by course", int()), query("upcoming", "Only sessions that have not started", json!({ "type": "boolean" }))],
                json!({ "200": data_list("LiveSession") })),
        },
        "/categories": {
            "get": op("Courses", "listCategories", "Course categories (organisation and platform-wide)", Some("courses:read"), &[],
                json!({ "200": data_list("Category") })),
        },
        "/users/{id}/badges": {
            "get": op("Recognition", "listUserBadges", "A member's badge awards, including revoked and expired ones", Some("badges:read"),
                &[path_id("id")], json!({ "200": data_list("BadgeAward"), "404": error_ref() })),
        },
        "/competency-frameworks": {
            "get": op("Recognition", "listCompetencyFrameworks", "Competency frameworks with their scale and competencies", Some("competencies:read"),
                &[], json!({ "200": data_list("CompetencyFramework") })),
        },
        "/learning-plans": {
            "get": op("Recognition", "listLearningPlans", "Learning plans with competency progress", Some("competencies:read"),
                &[query("user_id", "Filter by learner", int()),
                  query("status", "Filter by status", json!({ "type": "string", "enum": ["draft", "in_review", "active", "complete"] }))],
                json!({ "200": data_list("LearningPlan") })),
        },
        "/lti-tools": {
            "get": op("Integrations", "listLtiTools", "LTI 1.3 tools available to the organisation (its own and site-wide)", Some("lti:read"), &[],
                json!({ "200": data_list("LtiTool") })),
        },
    })
}

/// Collaborative activity paths (split out to keep `json!` shallow).
fn collaboration_paths() -> Value {
    json!({
        "/courses/{id}/activities": {
            "get": op("Activities", "listCourseActivities", "A course's collaborative activities (workshop, glossary, wiki, choice, feedback, database, H5P)", Some("activities:read"),
                &[path_id("id"), query("kind", "Filter by kind", json!({ "type": "string", "enum": ["workshop", "glossary", "wiki", "choice", "feedback", "database", "h5p"] }))],
                json!({ "200": data_list("CollaborativeActivity"), "404": error_ref() })),
        },
        "/activities/{id}/glossary-entries": {
            "get": op("Activities", "listGlossaryEntries", "Approved entries of a glossary", Some("activities:read"),
                &[path_id("id")], json!({ "200": data_list("GlossaryEntry"), "404": error_ref() })),
        },
        "/activities/{id}/choice-results": {
            "get": op("Activities", "getChoiceResults", "Answer counts per option of a choice (never names)", Some("activities:read"),
                &[path_id("id")], json!({ "200": data_list("ChoiceResult"), "404": error_ref() })),
        },
    })
}

fn collaboration_schemas() -> Value {
    let timestamp = json!({ "type": ["string", "null"], "format": "date-time" });
    json!({
        "CollaborativeActivity": { "type": "object", "properties": {
            "id": int(), "course_id": int(), "section_id": { "type": ["integer", "null"] },
            "kind": { "type": "string", "enum": ["workshop", "glossary", "wiki", "choice", "feedback", "database", "h5p"] },
            "title": string(), "opens_at": timestamp, "closes_at": timestamp,
            "phase": { "type": ["string", "null"], "description": "Workshop phase" },
            "grade_item_ids": { "type": "array", "items": int(), "description": "Assessment ids of the activity's gradebook columns" },
            "url": { "type": "string", "format": "uri" },
        } },
        "GlossaryEntry": { "type": "object", "properties": {
            "id": int(), "concept": string(), "definition": string(),
            "aliases": { "type": "array", "items": string() },
            "categories": { "type": "array", "items": string() },
            "created_at": { "type": "string", "format": "date-time" },
        } },
        "ChoiceResult": { "type": "object", "properties": {
            "option_id": int(), "text": string(), "answers": int(), "max_answers": { "type": ["integer", "null"] },
        } },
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
        "CourseOutline": { "type": "object", "properties": {
            "id": int(), "title": string(), "slug": string(),
            "format": { "type": "string", "enum": ["topics", "weekly", "single_activity"] },
            "group_mode": { "type": "string", "enum": ["none", "separate", "visible"] },
            "completion_criteria": { "type": ["object", "null"], "additionalProperties": true },
            "sections": { "type": "array", "items": { "type": "object", "properties": {
                "id": int(), "title": string(), "summary": { "type": ["string", "null"] }, "position": int(),
                "visible": { "type": "boolean" },
                "restrictions": { "type": ["object", "null"], "additionalProperties": true },
                "activities": { "type": "array", "items": { "$ref": "#/components/schemas/CourseActivity" } },
            } } },
        } },
        "CourseActivity": { "type": "object", "properties": {
            "id": int(), "kind": string(), "kind_label": { "type": ["string", "null"] }, "ref_id": { "type": ["integer", "null"] },
            "title": string(), "position": int(), "visible": { "type": "boolean" }, "indent": int(),
            "available_from": timestamp, "available_until": timestamp,
            "completion": { "type": "object", "additionalProperties": true },
            "completion_expected_at": timestamp,
            "restrictions": { "type": ["object", "null"], "additionalProperties": true },
            "group_mode": { "type": ["string", "null"] },
        } },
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
        "Member": { "type": "object", "properties": {
            "id": int(), "role": role_schema(), "custom_role_id": { "type": ["integer", "null"] },
            "joined_at": timestamp, "user": user_ref,
        } },
        "MemberRoleInput": { "type": "object", "required": ["role"], "properties": {
            "role": { "type": "string", "enum": ["admin", "instructor", "member"] },
        } },
        "Invitation": { "type": "object", "properties": {
            "id": int(), "email": string(), "role": role_schema(),
            "status": { "type": "string", "enum": ["pending", "accepted", "revoked", "expired"] },
            "expires_at": timestamp, "accepted_at": timestamp, "created_at": timestamp,
        } },
        "InvitationInput": { "type": "object", "required": ["email"], "properties": {
            "email": { "type": "string", "format": "email" },
            "role": { "type": "string", "enum": ["admin", "instructor", "member"], "default": "member" },
        } },
        "Assessment": { "type": "object", "properties": {
            "id": int(), "course_id": int(), "title": string(),
            "type": { "type": "string", "enum": ["quiz", "assignment", "survey"] },
            "passing_score": int(), "required_for_completion": { "type": "boolean" },
            "max_attempts": { "type": ["integer", "null"] }, "time_limit_minutes": { "type": ["integer", "null"] },
            "opens_at": timestamp, "closes_at": timestamp,
        } },
        "AssessmentDetail": { "allOf": [{ "$ref": "#/components/schemas/Assessment" }, { "type": "object", "properties": {
            "summary": { "type": "object", "properties": {
                "submissions": int(), "passed": int(), "awaiting_grading": int(), "average_score": { "type": "number" },
            } },
        } }] },
        "Submission": { "type": "object", "properties": {
            "id": int(), "assessment_id": int(), "user": user_ref, "attempt_number": int(),
            "status": { "type": "string", "enum": ["submitted", "graded", "returned"] },
            "workflow_state": { "type": "string", "enum": WORKFLOW_STATES },
            "released_at": timestamp,
            "score": int(), "raw_score": { "type": ["integer", "null"] }, "late_penalty": int(),
            "scale_value": { "type": ["integer", "null"] }, "team_id": { "type": ["integer", "null"] },
            "passed": { "type": "boolean" }, "feedback": { "type": ["string", "null"] },
            "graded_at": timestamp, "submitted_at": timestamp,
        } },
        "AnalyticsTotals": { "type": "object", "properties": {
            "learners": int(), "active_7d": int(), "active_30d": int(), "enrollments": int(), "completions": int(),
            "completion_rate": { "type": "number" }, "avg_progress": { "type": "number" },
        } },
        "Revenue": { "type": "object", "properties": { "course_id": int(), "currency": string(), "net_cents": int() } },
        "OrganizationAnalytics": { "type": "object", "properties": {
            "organization_id": int(), "members": int(), "courses": int(),
            "totals": { "$ref": "#/components/schemas/AnalyticsTotals" },
            "revenue": { "type": "array", "items": { "$ref": "#/components/schemas/Revenue" } },
        } },
        "CourseAnalytics": { "type": "object", "properties": {
            "course_id": int(), "title": string(),
            "totals": { "$ref": "#/components/schemas/AnalyticsTotals" },
            "metrics": { "type": ["object", "null"] },
            "revenue": { "type": "array", "items": { "$ref": "#/components/schemas/Revenue" } },
        } },
        "LtiTool": { "type": "object", "properties": {
            "id": int(), "name": string(), "client_id": string(), "issuer": string(), "launch_url": string(),
            "deployment_id": string(), "services": { "type": "array", "items": { "type": "string", "enum": ["ags", "nrps", "deep_linking"] } },
            "site_wide": { "type": "boolean" },
        } },
        "Cohort": { "type": "object", "properties": {
            "id": int(), "course_id": int(), "name": string(), "status": string(),
            "capacity": { "type": ["integer", "null"] }, "starts_at": timestamp, "ends_at": timestamp, "members": int(),
        } },
        "LiveSession": { "type": "object", "properties": {
            "id": int(), "course_id": int(), "cohort_id": { "type": ["integer", "null"] }, "title": string(),
            "starts_at": { "type": "string", "format": "date-time" }, "duration_minutes": int(), "status": string(),
        } },
        "Category": { "type": "object", "properties": {
            "id": int(), "parent_id": { "type": ["integer", "null"] }, "name": string(), "slug": string(),
            "description": { "type": ["string", "null"] }, "position": int(), "global": { "type": "boolean" },
        } },
        "WebhookEvent": { "type": "object", "properties": {
            "id": string(), "type": { "type": "string", "enum": EVENT_TYPES }, "api_version": string(),
            "created_at": string(), "organization_id": int(), "data": { "type": "object" },
        } },
    })
}

/// Badge, competency, and learning plan schemas (split out to keep `json!` shallow).
fn recognition_schemas() -> Value {
    let timestamp = json!({ "type": ["string", "null"], "format": "date-time" });

    json!({
        "BadgeAward": { "type": "object", "properties": {
            "uuid": string(), "state": { "type": "string", "enum": ["valid", "expired", "revoked"] },
            "method": { "type": "string", "enum": ["auto", "manual"] },
            "issued_at": { "type": "string", "format": "date-time" }, "expires_at": timestamp, "revoked_at": timestamp,
            "assertion_url": { "type": "string", "format": "uri" },
            "badge": { "type": "object", "properties": {
                "id": int(), "uuid": string(), "name": string(), "description": string(),
                "scope": { "type": "string", "enum": ["site", "organization", "course"] },
                "course_id": { "type": ["integer", "null"] }, "image_url": { "type": "string", "format": "uri" },
            } },
        } },
        "CompetencyFramework": { "type": "object", "properties": {
            "id": int(), "name": string(), "id_number": string(), "description": { "type": ["string", "null"] },
            "scale": { "type": "object", "properties": {
                "id": int(), "name": string(), "default_rating": int(),
                "levels": { "type": "array", "items": { "type": "object", "properties": {
                    "value": int(), "name": string(), "proficient": { "type": "boolean" },
                } } },
            } },
            "competencies": { "type": "array", "items": { "type": "object", "properties": {
                "id": int(), "parent_id": { "type": ["integer", "null"] }, "id_number": string(), "short_name": string(),
                "description": { "type": ["string", "null"] },
            } } },
        } },
        "LearningPlan": { "type": "object", "properties": {
            "id": int(), "user_id": int(), "template_id": { "type": ["integer", "null"] }, "name": string(),
            "status": { "type": "string", "enum": ["draft", "in_review", "active", "complete"] },
            "due_at": timestamp, "completed_at": timestamp,
            "competency_ids": { "type": "array", "items": int() },
            "progress": { "type": "object", "properties": { "proficient": int(), "total": int() } },
        } },
    })
}

fn merged(mut base: Value, extra: Value) -> Value {
    if let (Some(base), Value::Object(extra)) = (base.as_object_mut(), extra) {
        base.extend(extra);
    }
    base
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

fn idempotency_key() -> Value {
    json!({ "name": "Idempotency-Key", "in": "header", "description": "Makes retries safe for 24 hours; reuse with a different body returns 409.", "schema": { "type": "string", "maxLength": 255 } })
}

fn role_schema() -> Value {
    json!({ "type": "string", "enum": ["owner", "admin", "instructor", "member"] })
}

fn data_list(schema: &str) -> Value {
    json!({ "description": "OK", "content": { "application/json": { "schema": {
        "type": "object", "properties": { "data": { "type": "array", "items": { "$ref": format!("#/components/schemas/{schema}") } } },
    } } } })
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
