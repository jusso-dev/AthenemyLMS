# Developer Platform

Athenemy exposes an organisation-scoped REST API and signed outbound webhooks so CRMs, HRIS tools,
websites, data warehouses, and automation platforms can integrate without touching the database.

- Admin UI: `/dashboard/developer` (organisation owners/admins, or site admins)
- API reference: `/dashboard/developer/docs`, rendered from `/api/v1/openapi.json` (OpenAPI 3.1)
- TypeScript SDK: `sdk/typescript` · Bruno collection: `sdk/collections/athenemy` · examples: `sdk/examples`

## API keys

Admins create keys on the developer page. Each key belongs to one organisation and has:

| Field | Notes |
| --- | --- |
| Name | For your records |
| Scopes | `courses:read`, `enrollments:read`, `enrollments:write`, `progress:read`, `certificates:read`, `members:read`, `members:write`, `assessments:read`, `analytics:read`, `cohorts:read`, `live_sessions:read`, `webhooks:write`, `portal:read` |
| Expiry | Optional date; the key stops working at the end of that day (UTC) |
| Rate limit | Requests per minute for this key (default 120) |

The full key (`ath_live_…`) is shown **once**. Athenemy stores only its SHA-256 hash and a display
prefix. `last_used_at` is updated at most once a minute. Revoking a key takes effect immediately.
Key creation and revocation are written to the audit log.

## Calling the API

```bash
curl -H "Authorization: Bearer ath_live_…" http://localhost:8000/api/v1/me
```

| Method | Path | Scope |
| --- | --- | --- |
| GET | `/me` | any key |
| GET | `/courses`, `/courses/{id}` | `courses:read` |
| GET, POST | `/enrollments` | `enrollments:read` / `enrollments:write` |
| DELETE | `/enrollments/{id}` (cancels) | `enrollments:write` |
| GET | `/progress?user_id=&course_id=` | `progress:read` |
| GET | `/certificates`, `/certificates/{number}/verify` | `certificates:read` |
| GET | `/portal` | `portal:read` |
| GET | `/members` | `members:read` |
| PATCH, DELETE | `/members/{id}` (role change; remove) — never to/from `owner` | `members:write` |
| GET | `/invitations` | `members:read` |
| POST | `/invitations` (records `user.invited`, emails the invite) | `members:write` |
| GET | `/assessments`, `/assessments/{id}` (with grading summary) | `assessments:read` |
| GET | `/assessments/{id}/submissions` (scores and grades; no answers) | `assessments:read` |
| GET | `/analytics/organization`, `/analytics/courses/{id}` | `analytics:read` |
| GET | `/cohorts` | `cohorts:read` |
| GET | `/live-sessions?upcoming=true` | `live_sessions:read` |
| GET | `/categories` | `courses:read` |
| GET, POST | `/webhook-endpoints` | `webhooks:write` |
| GET, PUT, DELETE | `/webhook-endpoints/{id}` | `webhooks:write` |
| GET | `/openapi.json` | public |

Tenancy: every query is filtered by the key's organisation. Resources in other organisations return
`404`, never `403`, so keys cannot probe for existence. `POST /enrollments` accepts `course_id` plus
either `user_id` or `email` of an existing organisation member; it is idempotent (an existing active
enrolment returns `200`, a new or reactivated one `201`) and records `enrollment.created`.

### Idempotency

Send `Idempotency-Key: <unique string ≤ 255 chars>` on any `POST`. The first response (status and
body) is stored for **24 hours** per API key; a retry with the same key and the same method, path,
and body gets the stored response with `Idempotent-Replayed: true` and no side effects. Reusing the
key with a different body returns `409 idempotency_key_reused`; a retry while the first request is
still running returns `409 idempotency_in_progress`. 5xx responses are not stored, so they can be
retried with the same key. Records are purged daily.

### Request logs

Every authenticated request is logged with key id, method, path (no query string), status,
duration, request id, and whether it was an idempotent replay. Bodies and headers are never
stored. Admins browse them at `/dashboard/developer/api-logs` (filters: status class, key, date
range; paginated). Logs older than **30 days** are deleted by the daily `PurgeApiLogs` job.

### Errors

Every error uses one envelope, and every response carries `X-Request-Id`:

```json
{ "error": { "code": "permission_denied", "message": "This API key requires the enrollments:write scope.", "request_id": "6f1c…" } }
```

Codes: `authentication_required` (401: missing, invalid, revoked, or expired key), `permission_denied`
(403), `not_found` (404), `invalid_request` (422, with `fields` listing each field's messages),
`rate_limited` (429, with `Retry-After`), `internal_error` (5xx, details are never exposed).

### Pagination and rate limits

Lists return `{ data, page_info: { has_more, next_cursor } }`, newest first. Pass `next_cursor` back as
`cursor`; `limit` is 1–100 (default 25). Responses include `X-RateLimit-Limit` and
`X-RateLimit-Remaining`. Limits use Laravel's token-bucket rate limiter keyed by API key, stored in
the default cache (use `database` or `redis` in production so limits are shared across servers).

## Webhooks

Create endpoints on the developer page or via `POST /webhook-endpoints`. Endpoints must be public
HTTPS on port 443 without credentials; `localhost`, `.local`/`.internal` hosts, and private,
loopback, link-local, CGNAT, and metadata IP ranges are refused. DNS is re-resolved on every
attempt and the connection is pinned to vetted public addresses, so a rebinding answer cannot reach
internal services. Redirects are not followed and response bodies are not stored.

The signing secret (`whsec_…`) is shown once. It is stored with Laravel's encrypter
(`Encrypted<String>`, AES-256 with a MAC under `APP_KEY`; rotate with `APP_PREVIOUS_KEYS`).

### Delivery

Each event is a JSON `POST`:

```
Athenemy-Signature: t=1765065600,v1=<hex hmac-sha256(secret, "1765065600.<raw body>")>
Athenemy-Event: enrollment.created
Athenemy-Delivery: 1234
Content-Type: application/json
```

```json
{ "id": "evt_le_42", "type": "enrollment.created", "api_version": "2026-12-07", "created_at": "…", "organization_id": 1, "data": { … } }
```

Verify against the **raw** body, compare in constant time, and reject timestamps older than five
minutes. Test vector: secret `whsec_test`, `t=1765065600`, body
`{"id":"evt_1","type":"enrollment.created"}` → `v1=c87cad216793bcd2980c4376244c159970831d9a87e087ec4c78f8c54cbe9c1f`.

Node:

```js
import { verifyWebhook } from '@athenemy/sdk/webhooks';
const event = verifyWebhook(process.env.ATHENEMY_WEBHOOK_SECRET, req.headers['athenemy-signature'], rawBody);
```

Python:

```python
import hashlib, hmac, time
def verify(secret, header, raw_body, tolerance=300):
    parts = dict(p.split("=", 1) for p in header.split(","))
    t = int(parts.get("t", "0"))
    if not t or abs(time.time() - t) > tolerance:
        return False
    expected = hmac.new(secret.encode(), f"{t}.".encode() + raw_body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(expected, parts.get("v1", ""))
```

### Retries, replay, and testing

- Each attempt runs as a `DeliverWebhook` queue job; a retryable failure **releases the job back
  onto the queue** after the backoff below, so retries don't depend on the scheduler. `RetryDueWork`
  (every minute) remains a backstop for jobs lost by a crashed worker.
- Responses `2xx` mark the delivery `delivered`. Timeouts (15 s), connection errors, `408`, `429`, and
  `5xx` retry with exponential backoff — 1 m, 4 m, 16 m, 64 m, ~4 h, then 6 h — for up to **8 attempts**,
  then settle at `failed`. Other `4xx` responses fail immediately.
- Every attempt is recorded (status code, duration, error, signing timestamp) and shown in the
  endpoint's delivery log.
- **Replay** re-sends the same payload and event id with a fresh signature and a new retry budget.
- **Send test event** delivers a signed `endpoint.test` payload immediately and shows the response code.
- Disabled endpoints receive no events (tests still send). Each endpoint/event pair is delivered once
  (unique `(webhook_endpoint_id, event_key)`), so consumers should still de-duplicate on `id` because
  delivery is at-least-once.

Event types: `user.registered`, `user.invited`, `member.joined`, `member.removed`,
`enrollment.created`, `enrollment.cancelled`, `required_course.assigned`, `lesson.completed`,
`course.completed`, `certificate.issued`, `assessment.submitted`, `assessment.graded`,
`payment.succeeded`, `payment.failed`, `payment.refunded`, `discussion.replied`,
`live_session.scheduled`. Endpoints with no event types receive all of these. The scan events
`learner.inactive`, `enrollment.due_soon`, and `course.overdue` are only sent to endpoints that
subscribe to them explicitly.

## Running delivery

Webhook delivery runs on Laravel's queue and scheduler (see [Automations](AUTOMATIONS.md)):

```sh
laravel queue:work --concurrency=4      # executes DeliverWebhook and automation jobs
laravel schedule:work                   # or a cron entry running `schedule:run` every minute
```

## SDK and collection

`sdk/typescript` is a dependency-free, fetch-based client (members, invitations, assessments,
analytics, cohorts, live sessions, and categories included) (`new Athenemy({ apiKey, baseUrl })`) with
typed resources, `AthenemyError` (`status`, `code`, `message`, `requestId`, `fields`), async-iterator
pagination (`for await (const c of client.courses.list())`), retries for idempotent requests, and
`verifyWebhook`. Resource types are generated from the spec into `src/generated.ts`
(`npm run sdk:generate`, which runs `laravel developer:openapi`); `npm run sdk:check` fails when the
generated files drift from the spec and typechecks the SDK and examples — run it in CI.
`sdk/collections/athenemy` is a Bruno collection with a `Local` environment (`baseUrl`, secret `apiKey`).
`sdk/examples` contains `sync-members-from-csv`, `enroll-from-checkout`, and
`mirror-certificates-to-warehouse`.

Known gaps: the SDK is not published to npm.

### Local webhook receivers (development and tests only)

`WEBHOOK_ALLOWED_HOSTS=127.0.0.1,receiver.local` exempts listed hosts from the SSRF checks (HTTP,
any port, private addresses) **only when `APP_ENV` is `local` or `testing`**; production ignores the
setting. The end-to-end suite uses it to deliver to a receiver started by the test.
