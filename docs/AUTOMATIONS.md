# Automations

Organisation owners and admins build automation **recipes** at `/dashboard/automations`: when a
learning event happens (optionally only for one course), perform an action. Every run is logged with
its status, attempts, and error, and can be replayed. Learners see in-app notifications at
`/dashboard/notifications`.

## Why Laravel's queue and scheduler instead of Trigger.dev (#37, #51)

The Next.js app planned to adopt Trigger.dev for background execution because a serverless request
cannot own retries, delays, or cron. The Laravel for Rust port already has a durable, self-hostable
job system with exactly those properties, so Trigger.dev is **not** used:

| Need | Laravel for Rust |
| --- | --- |
| Durable background jobs with retries | Database (or Redis/SQS) queue + `queue:work` |
| Cron-style scans | `#[schedule::tasks]` in `src/console/mod.rs`, run by `schedule:run`/`schedule:work` |
| Retry timing and failure visibility | Stored on `automation_runs`/`webhook_deliveries` and shown in the UI |
| Self-hosting | No extra service, account, or SDK — one binary, one database |

Athenemy remains the source of truth: events, rules, runs, notification deliveries, and audit
records live in Postgres. The `AutomationRun.triggerDevRunId` idea from #51 is unnecessary; the run
id itself is the handle.

## How it works

1. **Outbox.** Domain code calls `actions::events::record(NewEvent { .. })`, which inserts a
   `learning_events` row (deduplicated by `(organization_id, idempotency_key)`) and dispatches
   `DispatchLearningEvents`.
2. **Fan-out** (`DispatchLearningEvents`, also scheduled every minute). In one transaction it claims
   undispatched events with `FOR UPDATE SKIP LOCKED`, creates one `automation_runs` row per matching
   enabled rule (unique `(automation_rule_id, learning_event_id)`), one `webhook_deliveries` row per
   subscribed active endpoint (unique `(webhook_endpoint_id, event_key)`), and marks the events
   dispatched. It then queues `RunAutomation` and `DeliverWebhook` jobs. Concurrent workers never
   double-dispatch, and a failure rolls back so the next sweep retries.
3. **Execution** (`RunAutomation`). The run is claimed atomically (`pending`/`retrying` → `running`),
   the action executes, and the run ends `succeeded`, `skipped` (rule paused/deleted, no learner), or
   `failed`. Transient failures (mail provider, database) become `retrying` with backoff of 30 s, 2 m,
   8 m, 32 m, up to 5 attempts; configuration errors (unknown course/cohort/endpoint) fail at once.
4. **Retries.** A retryable failure releases the `RunAutomation`/`DeliverWebhook` job back onto
   the queue after the stored backoff (queue-level retries, `tries` 5 and 8). `RetryDueWork` runs
   every minute as a backstop and queues runs and deliveries whose `next_retry_at` has passed, plus
   any left `running`/`sending` for over five minutes by a crashed worker. Claims are atomic, so a
   job picked up by both paths runs once.

## Triggers, actions, and templates

Triggers (all emitted where they happen, each with an idempotency key):

| Event | Emitted by |
| --- | --- |
| `user.registered` | Registration (once platform-wide, once per organisation joined at sign-up) |
| `user.invited` | Dashboard or API invitation |
| `member.joined` / `member.removed` | Invitation acceptance (incl. at sign-up) / dashboard or API removal |
| `enrollment.created` / `enrollment.cancelled` | Any enrolment / participant cancel, API `DELETE /enrollments` |
| `required_course.assigned` | Enrolment in a course with `required_for_members` (payload has `due_at`) |
| `lesson.completed`, `course.completed`, `certificate.issued` | Learning and SCORM progress |
| `assessment.submitted`, `assessment.graded` | Attempt submission and grading |
| `payment.succeeded`, `payment.failed`, `payment.refunded` | Checkout fulfilment, expired/declined checkout, refunds |
| `discussion.replied` | A reply to someone else's thread or post (targets that author) |
| `live_session.scheduled` | Instructor schedules a live session |
| `learner.inactive`, `enrollment.due_soon`, `course.overdue` | Daily scans |

Any rule may add a course condition.

| Action | Config | Effect |
| --- | --- | --- |
| Send an email | template, optional subject (`{course}`, `{due}`) and intro line | Sends a lifecycle email; logs a `notification_deliveries` row (`email`) |
| In-app notification | optional title (`{course}`) | Inserts a `notification_deliveries` row (`in_app`, `user_id`); feeds the unread badge |
| Email owners and admins | template | Emails every organisation owner/admin about the learner (overdue escalation) |
| Enrol in a course | course in the organisation | `actions::enrollments::enroll` (idempotent) |
| Add to a cohort | cohort in the organisation | Inserts `cohort_memberships` (idempotent) |
| Webhook | endpoint in the organisation | Queues a signed delivery to that endpoint |

Email templates (#52), in `resources/views/mail/automations/`: welcome / enrolment confirmation,
course completion congratulations, certificate issued, inactivity reminder, due-date reminder, and
assessment graded. All render HTML plus an auto-generated text part and escape every value.

## Built-in recipes, testing, and history (#53)

`/dashboard/automations` lists one-click presets — welcome, completion congratulations,
certificate issued, inactivity nudge, due-date reminder, required course assigned, overdue
reminder, and overdue escalation to owners/admins. Each installs an ordinary, editable rule.
**Test** on a rule dry-runs it against a sample event (the organisation's first matching course and
the admin as learner) and shows the rendered email/notification or the webhook payload; nothing is
sent, enrolled, or recorded. Run history (`/dashboard/automations/runs`) and the notification log
(`/dashboard/automations/notifications`) filter by status, recipe/channel, and date range, and are
paginated; each run opens a detail page with its event payload, rule config, attempts, error,
delivered notifications, and related webhook deliveries.

## Notification preferences

Learners choose email and in-app per category (enrolment, progress, assessments, reminders,
community, billing, account) at `/dashboard/notifications/preferences`. A disabled channel makes the
run `skipped` with the reason. Every automated email carries a signed one-click unsubscribe link
(`List-Unsubscribe` and `List-Unsubscribe-Post` headers too) that turns off that category's email
without signing in.

## Scheduled scans (#48)

| Job | Schedule | Emits |
| --- | --- | --- |
| `ScanInactivity` | daily 02:00 UTC | `learner.inactive` per rule and active enrolment whose latest activity (lesson progress, last access, or enrolment) is older than the rule's `inactive_days` (default 7) |
| `DueDateReminders` | daily 07:00 UTC | `enrollment.due_soon` per rule and active enrolment due within the rule's `within_days` (default 3) |
| `OverdueScan` | daily 07:30 UTC | `course.overdue` once per active enrolment past its due date per UTC day (`course.overdue:<enrolment>:<day>`) |
| `PurgeApiLogs` | daily 03:00 UTC | Deletes API request logs older than 30 days and expired idempotency records |

Scan events target only the rule that found them. Each carries an episode key (rule, enrolment, and
the activity or due timestamp) used as both the event's idempotency key and the
`notification_deliveries.idempotency_key`, so a learner is nudged **once per inactivity episode**
and once per due date, however often the scan runs. New activity starts a new episode.

## Replay and auditing (#53)

**Replay** on a run re-queues it for the same event and rule. A `succeeded` run is only replayed when
the admin ticks *Force*; without it, replays reuse the existing notification (idempotent default).
Forced replays use a fresh idempotency key and may send again. Rule create/update/enable/disable/
delete and replays are written to `audit_logs`. All mutations check organisation ownership on the
server and return `404` across organisations.

## Running it

```sh
laravel queue:work --concurrency=4
laravel schedule:work          # or cron: * * * * * /srv/app/athenemy schedule:run
```

Set `QUEUE_CONNECTION=database` (or `redis`) and `CACHE_STORE=database`/`redis` so rate limits and
schedule overlap locks are shared. Configure a real mailer (`MAIL_MAILER`, see Laravel's `mail.md`);
with `MAIL_MAILER=log`, emails are written to the log and marked sent. In tests the queue is `sync`,
so fan-out and execution happen inline.

Seed data: `database/seeders/developer.rs` adds an *enrollment.created → welcome email* rule for the
`academy` organisation when it exists.
