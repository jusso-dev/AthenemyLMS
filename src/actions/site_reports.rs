use laravel::cache;
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::RequestLog;

pub const REQUEST_LOG_DAYS: i64 = 14;
pub const SCHEDULER_KEY: &str = "site-health:scheduler-last-run";
const PER_PAGE: i64 = 50;

/// Which log streams the site log viewer merges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Learning,
    Audit,
    Request,
}

impl Source {
    pub fn parse(source: Option<&str>) -> Option<Self> {
        match source {
            Some("learning") => Some(Self::Learning),
            Some("audit") => Some(Self::Audit),
            Some("request") => Some(Self::Request),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct LogFilters {
    pub source: Option<Source>,
    pub user_id: Option<i64>,
    pub course_id: Option<i64>,
    pub action: Option<String>,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub page: i64,
}

#[derive(Serialize, laravel::db::FromRow)]
pub struct LogEntry {
    pub source: String,
    pub id: i64,
    pub action: String,
    pub user_id: Option<i64>,
    pub user_name: Option<String>,
    pub course_id: Option<i64>,
    pub detail: Option<String>,
    pub created_at: Timestamp,
}

/// Learning events, audit entries and request logs in one reverse-chronological stream.
pub async fn logs(filters: &LogFilters) -> laravel::Result<(Vec<LogEntry>, i64)> {
    let learning = matches!(filters.source, None | Some(Source::Learning));
    let audit = matches!(filters.source, None | Some(Source::Audit));
    let request = matches!(filters.source, None | Some(Source::Request));
    let (user_id, course_id, from, to) = (filters.user_id, filters.course_id, filters.from, filters.to);
    let action = filters
        .action
        .as_deref()
        .map(|action| format!("%{}%", action.replace(['%', '_'], "")));
    let offset = (filters.page.max(1) - 1) * PER_PAGE;

    let total = db::query!(
        "SELECT
           (SELECT COUNT(*) FROM learning_events e WHERE {learning}
              AND ({user_id} IS NULL OR e.user_id = {user_id}) AND ({course_id} IS NULL OR e.course_id = {course_id})
              AND ({action} IS NULL OR e.type ILIKE {action})
              AND ({from} IS NULL OR e.created_at >= {from}) AND ({to} IS NULL OR e.created_at < {to}))
         + (SELECT COUNT(*) FROM audit_logs a WHERE {audit} AND {course_id} IS NULL
              AND ({user_id} IS NULL OR a.actor_id = {user_id}) AND ({action} IS NULL OR a.action ILIKE {action})
              AND ({from} IS NULL OR a.created_at >= {from}) AND ({to} IS NULL OR a.created_at < {to}))
         + (SELECT COUNT(*) FROM request_logs r WHERE {request} AND {course_id} IS NULL
              AND ({user_id} IS NULL OR r.user_id = {user_id}) AND ({action} IS NULL OR r.path ILIKE {action})
              AND ({from} IS NULL OR r.created_at >= {from}) AND ({to} IS NULL OR r.created_at < {to}))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let entries = db::query!(
        "SELECT * FROM (
           SELECT 'learning' AS source, e.id, e.type AS action, e.user_id, u.name AS user_name, e.course_id,
                  c.title AS detail, e.created_at
             FROM learning_events e LEFT JOIN users u ON u.id = e.user_id LEFT JOIN courses c ON c.id = e.course_id
            WHERE {learning}
              AND ({user_id} IS NULL OR e.user_id = {user_id}) AND ({course_id} IS NULL OR e.course_id = {course_id})
              AND ({action} IS NULL OR e.type ILIKE {action})
              AND ({from} IS NULL OR e.created_at >= {from}) AND ({to} IS NULL OR e.created_at < {to})
           UNION ALL
           SELECT 'audit', a.id, a.action, a.actor_id, u.name, NULL::bigint,
                  a.entity_type || COALESCE(' #' || a.entity_id, ''), a.created_at
             FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_id
            WHERE {audit} AND {course_id} IS NULL
              AND ({user_id} IS NULL OR a.actor_id = {user_id}) AND ({action} IS NULL OR a.action ILIKE {action})
              AND ({from} IS NULL OR a.created_at >= {from}) AND ({to} IS NULL OR a.created_at < {to})
           UNION ALL
           SELECT 'request', r.id, r.method || ' ' || r.path, r.user_id, u.name, NULL::bigint,
                  r.status::text || ' · ' || r.duration_ms::text || ' ms', r.created_at
             FROM request_logs r LEFT JOIN users u ON u.id = r.user_id
            WHERE {request} AND {course_id} IS NULL
              AND ({user_id} IS NULL OR r.user_id = {user_id}) AND ({action} IS NULL OR r.path ILIKE {action})
              AND ({from} IS NULL OR r.created_at >= {from}) AND ({to} IS NULL OR r.created_at < {to})
         ) entries
         ORDER BY created_at DESC, id DESC
         LIMIT {PER_PAGE} OFFSET {offset}"
    )
    .select_as::<LogEntry>()
    .await?;

    Ok((entries, total))
}

pub fn per_page() -> i64 {
    PER_PAGE
}

/// Per-learner participation in a course: lessons viewed/completed, submissions, last activity.
pub async fn participation(course_id: i64) -> laravel::Result<Vec<Value>> {
    let rows = db::query!(
        "SELECT u.id, u.name, u.email, e.role, e.status, e.last_accessed_at,
                (SELECT COUNT(*) FROM lesson_progress lp JOIN lessons l ON l.id = lp.lesson_id
                   JOIN course_sections s ON s.id = l.section_id
                  WHERE lp.user_id = u.id AND s.course_id = {course_id}) AS lessons_viewed,
                (SELECT COUNT(*) FROM lesson_progress lp JOIN lessons l ON l.id = lp.lesson_id
                   JOIN course_sections s ON s.id = l.section_id
                  WHERE lp.user_id = u.id AND s.course_id = {course_id} AND lp.completed_at IS NOT NULL) AS lessons_completed,
                (SELECT COUNT(*) FROM assessment_submissions sb JOIN assessments a ON a.id = sb.assessment_id
                  WHERE sb.user_id = u.id AND a.course_id = {course_id} AND NOT sb.is_preview) AS submissions,
                (SELECT COUNT(*) FROM discussion_posts p JOIN discussion_threads t ON t.id = p.discussion_thread_id
                  WHERE p.author_id = u.id AND t.course_id = {course_id}) AS posts,
                (SELECT MAX(created_at) FROM learning_events le WHERE le.user_id = u.id AND le.course_id = {course_id}) AS last_event_at
           FROM enrollments e JOIN users u ON u.id = e.user_id
          WHERE e.course_id = {course_id}
          ORDER BY u.name, u.id"
    )
    .select()
    .await?;

    rows.iter()
        .map(|row| -> laravel::Result<Value> {
            Ok(json!({
                "id": row.try_get::<i64>("id")?,
                "name": row.try_get::<String>("name")?,
                "email": row.try_get::<String>("email")?,
                "role": row.try_get::<String>("role")?,
                "status": row.try_get::<String>("status")?,
                "lessons_viewed": row.try_get::<i64>("lessons_viewed")?,
                "lessons_completed": row.try_get::<i64>("lessons_completed")?,
                "submissions": row.try_get::<i64>("submissions")?,
                "posts": row.try_get::<i64>("posts")?,
                "last_active_at": row.try_get::<Option<Timestamp>>("last_event_at")?
                    .max(row.try_get::<Option<Timestamp>>("last_accessed_at")?),
            }))
        })
        .collect()
}

/// Distinct active users per day over the last `days` days, from events and requests.
pub async fn active_users(days: i64) -> laravel::Result<Vec<Value>> {
    let since: Timestamp = (laravel::now() - days.days()).timestamp();
    let rows = db::query!(
        "SELECT day::date::text AS day, COUNT(DISTINCT user_id) AS users FROM (
            SELECT date_trunc('day', created_at) AS day, user_id FROM learning_events
             WHERE user_id IS NOT NULL AND created_at >= {since}
            UNION ALL
            SELECT date_trunc('day', created_at), user_id FROM request_logs
             WHERE user_id IS NOT NULL AND created_at >= {since}
         ) activity GROUP BY day ORDER BY day"
    )
    .select()
    .await?;

    rows.iter()
        .map(|row| -> laravel::Result<Value> {
            Ok(json!({ "day": row.try_get::<String>("day")?, "users": row.try_get::<i64>("users")? }))
        })
        .collect()
}

/// Config-like changes from the audit log: site, organisation, privacy, roles, tools, keys.
pub async fn config_changes() -> laravel::Result<Vec<Value>> {
    let rows = db::query!(
        "SELECT a.id, a.action, a.entity_type, a.entity_id, a.metadata, a.created_at, u.name AS actor
           FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_id
          WHERE a.action LIKE 'organization.%' OR a.action LIKE 'privacy.%' OR a.action LIKE 'role.%'
             OR a.action LIKE 'lti.%' OR a.action LIKE 'user.role_changed' OR a.action LIKE 'portal.theme%'
             OR a.action LIKE 'commerce.enrollment_emails%' OR a.action LIKE 'settings.%'
          ORDER BY a.created_at DESC, a.id DESC LIMIT 200"
    )
    .select()
    .await?;

    rows.iter()
        .map(|row| -> laravel::Result<Value> {
            Ok(json!({
                "id": row.try_get::<i64>("id")?,
                "action": row.try_get::<String>("action")?,
                "entity": format!("{} {}", row.try_get::<String>("entity_type")?, row.try_get::<Option<String>>("entity_id")?.unwrap_or_default()),
                "metadata": row.try_get::<Option<Value>>("metadata")?,
                "actor": row.try_get::<Option<String>>("actor")?,
                "created_at": row.try_get::<Timestamp>("created_at")?,
            }))
        })
        .collect()
}

pub async fn record_request(
    user_id: Option<i64>,
    method: &str,
    path: &str,
    status: u16,
    duration_ms: u128,
    ip: Option<&str>,
) {
    let path: String = path.chars().take(512).collect();
    let result = laravel::model::create!(RequestLog {
        user_id,
        method,
        path,
        status: i32::from(status),
        duration_ms: duration_ms.min(i32::MAX as u128) as i32,
        ip_address: ip,
    })
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "couldn't record a request log");
    }
}

pub async fn purge_request_logs() -> laravel::Result<u64> {
    let cutoff: Timestamp = (laravel::now() - REQUEST_LOG_DAYS.days()).timestamp();
    RequestLog::query()
        .filter(RequestLog::created_at.lt(cutoff))
        .delete()
        .await
}

pub async fn scheduler_ran() -> laravel::Result<()> {
    cache::put(SCHEDULER_KEY, laravel::now().timestamp().to_string(), 7.days()).await
}

#[derive(Serialize)]
pub struct Health {
    pub queue: Value,
    pub failed_jobs: Vec<Value>,
    pub failed_job_count: i64,
    pub scheduler_last_run: Option<String>,
    pub storage: Value,
    pub mail: Value,
    pub database_bytes: Option<i64>,
}

pub async fn health() -> laravel::Result<Health> {
    let manager = laravel::queue::manager();
    let connection = manager.default_connection().to_owned();
    let queue_name = laravel::config()
        .queue
        .connections
        .get(&connection)
        .map(queue_name_of)
        .unwrap_or_else(|| "default".into());
    let queue = match manager.sizes(&connection, &queue_name).await {
        Ok(Some(sizes)) => json!({
            "connection": connection, "queue": queue_name,
            "pending": sizes.pending, "delayed": sizes.delayed, "reserved": sizes.reserved,
            "oldest_pending": sizes.oldest_pending.map(|at| at.to_string()),
        }),
        Ok(None) => json!({ "connection": connection, "queue": queue_name, "pending": null }),
        Err(error) => json!({ "connection": connection, "queue": queue_name, "error": error.to_string() }),
    };

    let failed_job_count = db::query!("SELECT COUNT(*) FROM failed_jobs")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    let failed_jobs = db::query!(
        "SELECT id, job_id, queue, LEFT(error, 400) AS error, failed_at, payload::json->>'job' AS job
           FROM failed_jobs ORDER BY id DESC LIMIT 20"
    )
    .select()
    .await?
    .iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "job_id": row.try_get::<String>("job_id")?,
            "queue": row.try_get::<String>("queue")?,
            "job": row.try_get::<Option<String>>("job")?,
            "error": row.try_get::<String>("error")?,
            "failed_at": row.try_get::<Timestamp>("failed_at")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    let storage = json!({
        "default_disk": laravel::config().filesystems.default,
        "course_media_bytes": db::query!("SELECT COALESCE(SUM(file_size), 0)::bigint FROM lesson_resources").scalar::<i64>().await?.unwrap_or(0)
            + db::query!("SELECT COALESCE(SUM(video_bytes), 0)::bigint FROM lessons").scalar::<i64>().await?.unwrap_or(0),
        "organization_asset_bytes": db::query!("SELECT COALESCE(SUM(size_bytes), 0)::bigint FROM organization_assets").scalar::<i64>().await?.unwrap_or(0),
        "backup_bytes": db::query!("SELECT COALESCE(SUM(size_bytes), 0)::bigint FROM course_backups").scalar::<i64>().await?.unwrap_or(0),
    });

    let mail_config = &laravel::config().mail;
    let failed_mail = db::query!(
        "SELECT COUNT(*) FROM notification_deliveries WHERE channel = 'email' AND status = 'failed' AND created_at > NOW() - INTERVAL '1 day'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let mail = json!({
        "mailer": mail_config.default,
        "failed_last_day": failed_mail,
        "status": if failed_mail > 0 { "degraded" } else { "ok" },
    });

    Ok(Health {
        queue,
        failed_jobs,
        failed_job_count,
        scheduler_last_run: cache::get::<String>(SCHEDULER_KEY).await?,
        storage,
        mail,
        database_bytes: db::query!("SELECT pg_database_size(current_database())")
            .scalar::<i64>()
            .await
            .ok()
            .flatten(),
    })
}

fn queue_name_of(connection: &laravel::config::queue::ConnectionConfig) -> String {
    use laravel::config::queue::ConnectionConfig;
    match connection {
        ConnectionConfig::Database(config) => config.queue.clone(),
        ConnectionConfig::Redis(config) => config.queue.clone(),
        ConnectionConfig::Sqs(config) => config.queue.clone(),
        _ => "default".into(),
    }
}

/// Retries a failed job through the framework's own `queue:retry`, which re-pushes the stored
/// payload on its original connection and queue for any driver.
pub async fn retry_failed_job(id: i64) -> laravel::Result<bool> {
    let Some(job_id) = db::query!("SELECT job_id FROM failed_jobs WHERE id = {id}")
        .scalar::<String>()
        .await?
    else {
        return Ok(false);
    };
    let binary = std::env::current_exe()?.to_string_lossy().into_owned();
    laravel::process::run([binary.as_str(), "queue:retry", job_id.as_str()])
        .await?
        .ensure_successful()?;

    Ok(true)
}
