use laravel::db;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;

use crate::models::User;

pub const INACTIVE_DAYS: i64 = 14;

/// IDs of every course the user may manage: all courses for admins, otherwise courses they
/// teach or that belong to an organisation where they hold a course-management role.
pub async fn managed_course_ids(user: &User) -> laravel::Result<Vec<i64>> {
    let (user_id, is_admin) = (user.id, user.is_admin());

    db::query!(
        "SELECT c.id FROM courses c
         WHERE {is_admin}
            OR c.instructor_id = {user_id}
            OR c.organization_id IN (
                SELECT m.organization_id FROM organization_memberships m
                WHERE m.user_id = {user_id} AND m.role IN ('owner', 'admin', 'instructor')
            )
         ORDER BY c.id"
    )
    .select_as::<i64>()
    .await
}

#[derive(Debug, Default, Serialize, db::FromRow)]
pub struct Totals {
    pub learners: i64,
    pub active_7d: i64,
    pub active_30d: i64,
    pub enrollments: i64,
    pub completions: i64,
    pub completion_rate: f64,
    pub avg_progress: f64,
}

pub async fn totals(course_ids: &[i64]) -> laravel::Result<Totals> {
    if course_ids.is_empty() {
        return Ok(Totals::default());
    }

    let now = laravel::now();
    let (week_ago, month_ago) = (now.minus(7.days()).timestamp(), now.minus(30.days()).timestamp());

    Ok(db::query!(
        "WITH enr AS (
             SELECT e.* FROM enrollments e
             WHERE e.course_id IN ({...course_ids}) AND e.status IN ('active', 'completed')
         ),
         seen AS (
             SELECT lp.user_id, s.course_id, MAX(lp.last_seen_at) AS last_seen, COUNT(lp.completed_at) AS done
             FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id IN ({...course_ids}) AND l.visible AND s.visible
             GROUP BY lp.user_id, s.course_id
         ),
         lesson_totals AS (
             SELECT s.course_id, COUNT(l.id) AS total
             FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id IN ({...course_ids}) AND l.visible AND s.visible
             GROUP BY s.course_id
         )
         SELECT
             COUNT(DISTINCT enr.user_id) AS learners,
             COUNT(DISTINCT enr.user_id) FILTER (WHERE GREATEST(enr.last_accessed_at, seen.last_seen) >= {week_ago}) AS active_7d,
             COUNT(DISTINCT enr.user_id) FILTER (WHERE GREATEST(enr.last_accessed_at, seen.last_seen) >= {month_ago}) AS active_30d,
             COUNT(enr.id) AS enrollments,
             COUNT(enr.id) FILTER (WHERE enr.status = 'completed') AS completions,
             COALESCE(COUNT(enr.id) FILTER (WHERE enr.status = 'completed') * 100.0 / NULLIF(COUNT(enr.id), 0), 0)::float8 AS completion_rate,
             COALESCE(AVG(CASE WHEN lt.total > 0 THEN LEAST(100.0, COALESCE(seen.done, 0) * 100.0 / lt.total) ELSE 0 END), 0)::float8 AS avg_progress
         FROM enr
         LEFT JOIN seen ON seen.user_id = enr.user_id AND seen.course_id = enr.course_id
         LEFT JOIN lesson_totals lt ON lt.course_id = enr.course_id"
    )
    .select_one_as::<Totals>()
    .await?
    .unwrap_or_default())
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct Revenue {
    pub course_id: i64,
    pub currency: String,
    pub net_cents: i64,
}

/// Net revenue (charged minus refunded) per course and currency.
pub async fn revenue(course_ids: &[i64]) -> laravel::Result<Vec<Revenue>> {
    if course_ids.is_empty() {
        return Ok(Vec::new());
    }

    db::query!(
        "SELECT p.course_id, LOWER(p.currency) AS currency,
                SUM(p.amount_cents - p.refunded_amount_cents)::bigint AS net_cents
         FROM payments p
         WHERE p.course_id IN ({...course_ids})
           AND p.status IN ('paid', 'partially_refunded', 'refunded', 'disputed')
         GROUP BY p.course_id, LOWER(p.currency)
         ORDER BY p.course_id, currency"
    )
    .select_as::<Revenue>()
    .await
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CurrencyTotal {
    pub currency: String,
    pub net_cents: i64,
}

pub fn revenue_by_currency(rows: &[Revenue]) -> Vec<CurrencyTotal> {
    let mut totals: std::collections::BTreeMap<&str, i64> = std::collections::BTreeMap::new();
    for row in rows {
        *totals.entry(row.currency.as_str()).or_default() += row.net_cents;
    }

    totals
        .into_iter()
        .map(|(currency, net_cents)| CurrencyTotal {
            currency: currency.to_string(),
            net_cents,
        })
        .collect()
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct Period {
    pub period: Timestamp,
    pub enrollments: i64,
    pub completions: i64,
}

/// Enrolments and completions per day, week, or month, with empty periods filled in.
pub async fn timeline(course_ids: &[i64], unit: &str, periods: i64) -> laravel::Result<Vec<Period>> {
    let unit = match unit {
        "day" | "week" | "month" => unit,
        _ => "week",
    };
    let span = match unit {
        "day" => (periods - 1).days(),
        "week" => ((periods - 1) * 7).days(),
        _ => (periods - 1).months(),
    };
    let to = laravel::now().timestamp();
    let from = laravel::now().minus(span).timestamp();
    let step = format!("1 {unit}");
    let ids: Vec<i64> = if course_ids.is_empty() {
        vec![0]
    } else {
        course_ids.to_vec()
    };

    db::query!(
        "WITH buckets AS (
             SELECT generate_series(date_trunc({unit}, {from}::timestamp), date_trunc({unit}, {to}::timestamp), {step}::interval) AS period
         ),
         joined AS (
             SELECT date_trunc({unit}, e.created_at) AS period, COUNT(*) AS total
             FROM enrollments e WHERE e.course_id IN ({...ids}) AND e.created_at >= date_trunc({unit}, {from}::timestamp)
             GROUP BY 1
         ),
         completed AS (
             SELECT date_trunc({unit}, e.completed_at) AS period, COUNT(*) AS total
             FROM enrollments e WHERE e.course_id IN ({...ids}) AND e.completed_at >= date_trunc({unit}, {from}::timestamp)
             GROUP BY 1
         )
         SELECT b.period, COALESCE(j.total, 0) AS enrollments, COALESCE(c.total, 0) AS completions
         FROM buckets b
         LEFT JOIN joined j ON j.period = b.period
         LEFT JOIN completed c ON c.period = b.period
         ORDER BY b.period"
    )
    .select_as::<Period>()
    .await
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct CourseMetric {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub status: String,
    pub learners: i64,
    pub active_30d: i64,
    pub completions: i64,
    pub completion_rate: f64,
    pub avg_progress: f64,
}

pub const COURSE_SORTS: [&str; 6] = [
    "title",
    "learners",
    "active_30d",
    "completions",
    "completion_rate",
    "avg_progress",
];

/// One page of per-course metrics. `sort` must be one of [`COURSE_SORTS`]; it is bound as a value
/// and matched in SQL, never interpolated.
pub async fn course_metrics(
    course_ids: &[i64],
    sort: &str,
    descending: bool,
    limit: i64,
    offset: i64,
) -> laravel::Result<Vec<CourseMetric>> {
    if course_ids.is_empty() {
        return Ok(Vec::new());
    }

    let sort = if COURSE_SORTS.contains(&sort) { sort } else { "learners" };
    let month_ago = laravel::now().minus(30.days()).timestamp();

    db::query!(
        "WITH seen AS (
             SELECT lp.user_id, s.course_id, MAX(lp.last_seen_at) AS last_seen, COUNT(lp.completed_at) AS done
             FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id IN ({...course_ids}) AND l.visible AND s.visible
             GROUP BY lp.user_id, s.course_id
         ),
         lesson_totals AS (
             SELECT s.course_id, COUNT(l.id) AS total
             FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id IN ({...course_ids}) AND l.visible AND s.visible
             GROUP BY s.course_id
         ),
         metrics AS (
             SELECT c.id, c.title, c.slug, c.status,
                    COUNT(e.id) AS learners,
                    COUNT(e.id) FILTER (WHERE GREATEST(e.last_accessed_at, seen.last_seen) >= {month_ago}) AS active_30d,
                    COUNT(e.id) FILTER (WHERE e.status = 'completed') AS completions,
                    COALESCE(COUNT(e.id) FILTER (WHERE e.status = 'completed') * 100.0 / NULLIF(COUNT(e.id), 0), 0)::float8 AS completion_rate,
                    COALESCE(AVG(CASE WHEN lt.total > 0 THEN LEAST(100.0, COALESCE(seen.done, 0) * 100.0 / lt.total) ELSE 0 END), 0)::float8 AS avg_progress
             FROM courses c
             LEFT JOIN enrollments e ON e.course_id = c.id AND e.status IN ('active', 'completed')
             LEFT JOIN seen ON seen.user_id = e.user_id AND seen.course_id = c.id
             LEFT JOIN lesson_totals lt ON lt.course_id = c.id
             WHERE c.id IN ({...course_ids})
             GROUP BY c.id
         )
         SELECT * FROM metrics
         ORDER BY
             CASE WHEN {sort} = 'title' AND NOT {descending} THEN LOWER(title) END ASC,
             CASE WHEN {sort} = 'title' AND {descending} THEN LOWER(title) END DESC,
             CASE WHEN NOT {descending} THEN CASE {sort}
                 WHEN 'learners' THEN learners::float8 WHEN 'active_30d' THEN active_30d::float8
                 WHEN 'completions' THEN completions::float8 WHEN 'completion_rate' THEN completion_rate
                 WHEN 'avg_progress' THEN avg_progress END END ASC,
             CASE WHEN {descending} THEN CASE {sort}
                 WHEN 'learners' THEN learners::float8 WHEN 'active_30d' THEN active_30d::float8
                 WHEN 'completions' THEN completions::float8 WHEN 'completion_rate' THEN completion_rate
                 WHEN 'avg_progress' THEN avg_progress END END DESC,
             id ASC
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<CourseMetric>()
    .await
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct LearnerProgress {
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub status: String,
    pub enrolled_at: Timestamp,
    pub due_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub lessons_done: i64,
    pub lessons_total: i64,
    pub progress: i64,
    pub last_active_at: Option<Timestamp>,
    pub assessment_avg: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    OnTrack,
    Inactive,
    Overdue,
}

impl LearnerProgress {
    /// Learners who still have work to do but have gone quiet or passed their due date.
    pub fn risk(&self, now: Timestamp) -> Risk {
        if self.status != "active" {
            return Risk::OnTrack;
        }

        if self.due_at.is_some_and(|due| due < now) {
            return Risk::Overdue;
        }

        let last = self.last_active_at.unwrap_or(self.enrolled_at);
        if last < now.minus(INACTIVE_DAYS.days()) {
            return Risk::Inactive;
        }

        Risk::OnTrack
    }
}

/// One page of a course's learners with their progress. `at_risk_only` keeps the learners
/// [`LearnerProgress::risk`] flags, filtered in SQL so the page and count agree...
pub async fn learner_progress(
    course_id: i64,
    at_risk_only: bool,
    now: Timestamp,
    limit: i64,
    offset: i64,
) -> laravel::Result<Vec<LearnerProgress>> {
    let cutoff = now.minus(INACTIVE_DAYS.days());

    db::query!(
        "WITH lesson_totals AS (
             SELECT COUNT(l.id) AS total
             FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND l.visible AND s.visible
         ),
         done AS (
             SELECT lp.user_id, COUNT(lp.completed_at) AS done, MAX(lp.last_seen_at) AS last_seen
             FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND l.visible AND s.visible
             GROUP BY lp.user_id
         ),
         scores AS (
             SELECT best.user_id, AVG(best.score)::float8 AS assessment_avg
             FROM (
                 SELECT sub.user_id, sub.assessment_id, MAX(sub.score) AS score
                 FROM assessment_submissions sub JOIN assessments a ON a.id = sub.assessment_id
                 WHERE a.course_id = {course_id} AND NOT sub.is_preview
                 GROUP BY sub.user_id, sub.assessment_id
             ) best
             GROUP BY best.user_id
         )
         SELECT u.id AS user_id, u.name, u.email, e.status, e.created_at AS enrolled_at, e.due_at, e.completed_at,
                COALESCE(d.done, 0) AS lessons_done, t.total AS lessons_total,
                CASE WHEN t.total > 0 THEN LEAST(100, COALESCE(d.done, 0) * 100 / t.total) ELSE 0 END AS progress,
                GREATEST(e.last_accessed_at, d.last_seen) AS last_active_at,
                sc.assessment_avg
         FROM enrollments e
         JOIN users u ON u.id = e.user_id
         CROSS JOIN lesson_totals t
         LEFT JOIN done d ON d.user_id = e.user_id
         LEFT JOIN scores sc ON sc.user_id = e.user_id
         WHERE e.course_id = {course_id} AND e.status <> 'cancelled'
           AND (NOT {at_risk_only} OR (e.status = 'active' AND (
                e.due_at < {now}
                OR COALESCE(GREATEST(e.last_accessed_at, d.last_seen), e.created_at) < {cutoff})))
         ORDER BY u.name, u.id
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<LearnerProgress>()
    .await
}

pub async fn learner_count(course_id: i64, at_risk_only: bool, now: Timestamp) -> laravel::Result<i64> {
    let cutoff = now.minus(INACTIVE_DAYS.days());

    Ok(db::query!(
        "SELECT COUNT(*) FROM enrollments e
         LEFT JOIN (
             SELECT lp.user_id, MAX(lp.last_seen_at) AS last_seen
             FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND l.visible AND s.visible
             GROUP BY lp.user_id
         ) d ON d.user_id = e.user_id
         WHERE e.course_id = {course_id} AND e.status <> 'cancelled'
           AND (NOT {at_risk_only} OR (e.status = 'active' AND (
                e.due_at < {now}
                OR COALESCE(GREATEST(e.last_accessed_at, d.last_seen), e.created_at) < {cutoff})))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct LessonColumn {
    pub id: i64,
    pub title: String,
}

pub async fn lesson_columns(course_id: i64) -> laravel::Result<Vec<LessonColumn>> {
    db::query!(
        "SELECT l.id, l.title FROM lessons l JOIN course_sections s ON s.id = l.section_id
         WHERE s.course_id = {course_id} AND l.visible AND s.visible
         ORDER BY s.position, s.id, l.position, l.id"
    )
    .select_as::<LessonColumn>()
    .await
}

#[derive(Debug, db::FromRow)]
pub struct CompletedLesson {
    pub user_id: i64,
    pub lesson_id: i64,
}

/// Completed (learner, lesson) pairs for the given learners, for the activity completion matrix.
pub async fn completed_lessons(course_id: i64, user_ids: &[i64]) -> laravel::Result<Vec<CompletedLesson>> {
    if user_ids.is_empty() {
        return Ok(Vec::new());
    }

    db::query!(
        "SELECT lp.user_id, lp.lesson_id
         FROM lesson_progress lp
         JOIN lessons l ON l.id = lp.lesson_id
         JOIN course_sections s ON s.id = l.section_id
         WHERE s.course_id = {course_id} AND lp.completed_at IS NOT NULL AND lp.user_id IN ({...user_ids})"
    )
    .select_as::<CompletedLesson>()
    .await
}

/// Renders CSV, quoting as needed and neutralising spreadsheet formula prefixes.
pub fn csv(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    let line = |cells: Vec<String>| cells.join(",") + "\r\n";

    if !headers.is_empty() {
        out.push_str(&line(headers.iter().map(|header| csv_cell(header)).collect()));
    }
    for row in rows {
        out.push_str(&line(row.iter().map(|cell| csv_cell(cell)).collect()));
    }

    out
}

fn csv_cell(value: &str) -> String {
    let is_number = value.parse::<f64>().is_ok();
    let guarded = if !is_number && value.trim_start().starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    };

    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}
