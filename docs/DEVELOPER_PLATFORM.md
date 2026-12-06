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
| Scopes | `courses:read`, `enrollments:read`, `enrollments:write`, `progress:read`, `certificates:read`, `webhooks:write`, `portal:read` |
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
| GET, POST | `/webhook-endpoints` | `webhooks:write` |
| GET, PUT, DELETE | `/webhook-endpoints/{id}` | `webhooks:write` |
| GET | `/openapi.json` | public |

Tenancy: every query is filtered by the key's organisation. Resources in other organisations return
`404`, never `403`, so keys cannot probe for existence. `POST /enrollments` accepts `course_id` plus
either `user_id` or `email` of an existing organisation member; it is idempotent (an existing active
enrolment returns `200`, a new or reactivated one `201`) and records `enrollment.created`.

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

Event types: `enrollment.created`, `lesson.completed`, `course.completed`, `assessment.submitted`,
`assessment.graded`, `certificate.issued`, `payment.succeeded`, `payment.refunded`, `member.joined`.
Endpoints with no event types receive all of these. The scan events `learner.inactive` and
`enrollment.due_soon` are only sent to endpoints that subscribe to them explicitly.

## Running delivery

Webhook delivery runs on Laravel's queue and scheduler (see [Automations](AUTOMATIONS.md)):

```sh
laravel queue:work --concurrency=4      # executes DeliverWebhook and automation jobs
laravel schedule:work                   # or a cron entry running `schedule:run` every minute
```

## SDK and collection

`sdk/typescript` is a dependency-free, fetch-based client (`new Athenemy({ apiKey, baseUrl })`) with
typed resources, `AthenemyError` (`status`, `code`, `message`, `requestId`, `fields`), async-iterator
pagination (`for await (const c of client.courses.list())`), retries for idempotent requests, and
`verifyWebhook`. Types mirror the OpenAPI schemas by hand; keep them in sync when the spec changes.
`sdk/collections/athenemy` is a Bruno collection with a `Local` environment (`baseUrl`, secret `apiKey`).
`sdk/examples` contains `sync-members-from-csv`, `enroll-from-checkout`, and
`mirror-certificates-to-warehouse`.

Known gaps: the SDK is not published to npm and there is no CI drift check between the OpenAPI
document and the SDK types; the server does not yet persist `Idempotency-Key` (enrolment creation is
naturally idempotent; endpoint creation is not).
