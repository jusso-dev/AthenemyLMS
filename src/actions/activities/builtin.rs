//! The activity kinds Athenemy ships with.

use std::collections::HashMap;

use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;

use super::completion::Rule;
use super::{Activity, Creation, Evidence, Signal, Source, Summary};
use crate::actions::authoring;
use crate::models::{Course, Lesson, PageActivity, UrlActivity};

pub struct LessonActivity;

impl Activity for LessonActivity {
    const KEY: &'static str = "lesson";
    const LABEL: &'static str = "Lesson";
    const DESCRIPTION: &'static str = "Notes, video and downloads that learners work through and tick off.";
    const ICON: &'static str = "book-open";
    const SIGNALS: &'static [Signal] = &[Signal::View];
    const CREATION: Creation = Creation::Inline;

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        let rows = db::query!(
            "SELECT l.id, l.title, l.duration_minutes, l.visible, l.video_url IS NOT NULL OR l.video_asset_key IS NOT NULL AS has_video
             FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND l.id IN ({...ref_ids})"
        )
        .select()
        .await?;

        let mut summaries = HashMap::new();
        for row in rows {
            let minutes: i32 = row.try_get("duration_minutes")?;
            let has_video: bool = row.try_get("has_video")?;
            let detail = match (has_video, minutes) {
                (true, 0) => Some("Video".to_owned()),
                (true, minutes) => Some(format!("Video · {minutes} min")),
                (false, 0) => None,
                (false, minutes) => Some(format!("{minutes} min")),
            };
            summaries.insert(
                row.try_get("id")?,
                Summary {
                    title: row.try_get("title")?,
                    detail,
                    hidden: !row.try_get::<bool>("visible")?,
                },
            );
        }

        Ok(summaries)
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/lessons/{}", course.slug, ref_id.unwrap_or_default())
    }

    fn teacher_url(course: &Course, ref_id: Option<i64>) -> Option<String> {
        ref_id.map(|id| format!("/dashboard/courses/{}/lessons/{id}/edit", course.slug))
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT lp.user_id, lp.lesson_id, lp.completed_at IS NOT NULL AS done
             FROM lesson_progress lp
             JOIN lessons l ON l.id = lp.lesson_id
             JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} AND lp.user_id IN ({...user_ids}) AND lp.lesson_id IN ({...ref_ids})"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let done: bool = row.try_get("done")?;
                Ok(Evidence {
                    user_id: row.try_get("user_id")?,
                    ref_id: Some(row.try_get("lesson_id")?),
                    viewed: done,
                    manual_complete: done,
                    ..Evidence::default()
                })
            })
            .collect()
    }

    async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        let rows = db::query!(
            "SELECT l.id, l.section_id FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE s.course_id = {course_id} ORDER BY l.position, l.id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Source {
                    ref_id: row.try_get("id")?,
                    section_id: Some(row.try_get("section_id")?),
                    pinned: true,
                })
            })
            .collect::<laravel::Result<Vec<_>>>()
            .map(Some)
    }

    async fn relocate(ref_id: i64, section_id: i64) -> laravel::Result<()> {
        let Some(mut lesson) = Lesson::find(ref_id).await? else {
            return Ok(());
        };
        if lesson.section_id == section_id {
            return Ok(());
        }

        let slug = authoring::unique_lesson_slug(section_id, &lesson.slug, Some(lesson.id)).await?;
        update!(lesson { section_id, slug }).await?;

        Ok(())
    }
}

pub struct PageActivityKind;

impl Activity for PageActivityKind {
    const KEY: &'static str = "page";
    const LABEL: &'static str = "Page";
    const DESCRIPTION: &'static str = "A single page of formatted text, like a reading or instructions.";
    const ICON: &'static str = "file-text";
    const SIGNALS: &'static [Signal] = &[Signal::View];
    const CREATION: Creation = Creation::Inline;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.view = true)
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        Ok(PageActivity::query()
            .filter(PageActivity::course_id.eq(course_id) & PageActivity::id.is_in(ref_ids))
            .get()
            .await?
            .into_iter()
            .map(|page| {
                (
                    page.id,
                    Summary {
                        title: page.title,
                        detail: None,
                        hidden: false,
                    },
                )
            })
            .collect())
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/pages/{}", course.slug, ref_id.unwrap_or_default())
    }

    async fn remove(ref_id: i64) -> laravel::Result<()> {
        PageActivity::query()
            .filter(PageActivity::id.eq(ref_id))
            .delete()
            .await?;
        Ok(())
    }
}

pub struct UrlActivityKind;

impl Activity for UrlActivityKind {
    const KEY: &'static str = "url";
    const LABEL: &'static str = "Link";
    const DESCRIPTION: &'static str = "Send learners to a web page, article or tool outside Athenemy.";
    const ICON: &'static str = "link";
    const SIGNALS: &'static [Signal] = &[Signal::View];
    const CREATION: Creation = Creation::Inline;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.view = true)
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        Ok(UrlActivity::query()
            .filter(UrlActivity::course_id.eq(course_id) & UrlActivity::id.is_in(ref_ids))
            .get()
            .await?
            .into_iter()
            .map(|link| {
                let host = url::Url::parse(&link.url)
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_owned));
                (
                    link.id,
                    Summary {
                        title: link.title,
                        detail: host,
                        hidden: false,
                    },
                )
            })
            .collect())
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/links/{}", course.slug, ref_id.unwrap_or_default())
    }

    async fn remove(ref_id: i64) -> laravel::Result<()> {
        UrlActivity::query().filter(UrlActivity::id.eq(ref_id)).delete().await?;
        Ok(())
    }
}

pub struct AssessmentActivity;

impl Activity for AssessmentActivity {
    const KEY: &'static str = "assessment";
    const LABEL: &'static str = "Quiz or assignment";
    const DESCRIPTION: &'static str = "Auto-marked quizzes, graded assignments and surveys with attempts and feedback.";
    const ICON: &'static str = "clipboard-check";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Grade, Signal::Pass];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.pass = true)
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        let rows = db::query!(
            "SELECT id, title, type, required_for_completion, closes_at FROM assessments
             WHERE course_id = {course_id} AND id IN ({...ref_ids})"
        )
        .select()
        .await?;

        let mut summaries = HashMap::new();
        for row in rows {
            let kind: String = row.try_get("type")?;
            let required: bool = row.try_get("required_for_completion")?;
            let closes: Option<Timestamp> = row.try_get("closes_at")?;
            let mut detail = capitalise(&kind);
            if required {
                detail.push_str(" · required");
            }
            if let Some(closes) = closes {
                detail.push_str(&format!(" · closes {}", closes.strftime("%-d %b %Y")));
            }
            summaries.insert(
                row.try_get("id")?,
                Summary {
                    title: row.try_get("title")?,
                    detail: Some(detail),
                    hidden: false,
                },
            );
        }

        Ok(summaries)
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/assessments/{}", course.slug, ref_id.unwrap_or_default())
    }

    fn teacher_url(course: &Course, ref_id: Option<i64>) -> Option<String> {
        Some(match ref_id {
            Some(id) => format!("/dashboard/courses/{}/assessments/{id}", course.slug),
            None => format!("/dashboard/courses/{}/assessments/create", course.slug),
        })
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT s.user_id, s.assessment_id,
                    MAX(s.score) FILTER (WHERE s.status <> 'submitted') AS grade,
                    BOOL_OR(s.passed) AS passed
             FROM assessment_submissions s
             JOIN assessments a ON a.id = s.assessment_id
             JOIN enrollments e ON e.user_id = s.user_id AND e.course_id = a.course_id
             WHERE a.course_id = {course_id} AND s.user_id IN ({...user_ids}) AND s.assessment_id IN ({...ref_ids})
               AND NOT s.is_preview AND s.created_at >= COALESCE(e.progress_reset_at, 'epoch'::timestamptz)
             GROUP BY s.user_id, s.assessment_id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let grade: Option<i32> = row.try_get("grade")?;
                let passed: Option<bool> = row.try_get("passed")?;
                Ok(Evidence {
                    user_id: row.try_get("user_id")?,
                    ref_id: Some(row.try_get("assessment_id")?),
                    viewed: true,
                    grade: grade.map(f64::from),
                    passed: grade.map(|_| passed.unwrap_or(false)),
                    ..Evidence::default()
                })
            })
            .collect()
    }

    async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        let rows = db::query!(
            "SELECT id, section_id FROM assessments a WHERE course_id = {course_id}
               AND NOT EXISTS (SELECT 1 FROM collaborative_activities c
                               WHERE c.assessment_id = a.id OR c.secondary_assessment_id = a.id)
             ORDER BY position, id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let section_id: Option<i64> = row.try_get("section_id")?;
                Ok(Source {
                    ref_id: row.try_get("id")?,
                    section_id,
                    pinned: section_id.is_some(),
                })
            })
            .collect::<laravel::Result<Vec<_>>>()
            .map(Some)
    }

    async fn relocate(ref_id: i64, section_id: i64) -> laravel::Result<()> {
        db::query!("UPDATE assessments SET section_id = {section_id} WHERE id = {ref_id}")
            .update()
            .await?;
        Ok(())
    }
}

pub struct ScormActivity;

impl Activity for ScormActivity {
    const KEY: &'static str = "scorm";
    const LABEL: &'static str = "SCORM package";
    const DESCRIPTION: &'static str = "Interactive content exported from tools like Articulate or Captivate.";
    const ICON: &'static str = "package";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Native, Signal::Grade, Signal::Pass];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.native = true)
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        let rows = db::query!(
            "SELECT id, title, status FROM external_packages WHERE course_id = {course_id} AND id IN ({...ref_ids})"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let status: String = row.try_get("status")?;
                Ok((
                    row.try_get("id")?,
                    Summary {
                        title: row.try_get("title")?,
                        detail: Some("Interactive".to_owned()),
                        hidden: status != "ready",
                    },
                ))
            })
            .collect()
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/packages/{}", course.slug, ref_id.unwrap_or_default())
    }

    fn teacher_url(course: &Course, _ref_id: Option<i64>) -> Option<String> {
        Some(format!("/dashboard/courses/{}/packages", course.slug))
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT t.user_id, t.external_package_id,
                    t.completion_status IN ('completed', 'passed') AS done,
                    t.success_status, COALESCE(t.score_scaled * 100, t.score_raw) AS grade
             FROM external_package_attempts t
             JOIN enrollments e ON e.user_id = t.user_id AND e.course_id = t.course_id
             WHERE t.course_id = {course_id} AND t.user_id IN ({...user_ids}) AND t.external_package_id IN ({...ref_ids})
               AND t.updated_at >= COALESCE(e.progress_reset_at, 'epoch'::timestamptz)"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let success: Option<String> = row.try_get("success_status")?;
                Ok(Evidence {
                    user_id: row.try_get("user_id")?,
                    ref_id: Some(row.try_get("external_package_id")?),
                    viewed: true,
                    native_complete: row.try_get("done")?,
                    grade: row.try_get("grade")?,
                    passed: match success.as_deref() {
                        Some("passed") => Some(true),
                        Some("failed") => Some(false),
                        _ => None,
                    },
                    ..Evidence::default()
                })
            })
            .collect()
    }

    async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        let rows = db::query!(
            "SELECT p.id, l.section_id FROM external_packages p
             LEFT JOIN lessons l ON l.id = p.lesson_id
             WHERE p.course_id = {course_id}
             ORDER BY p.created_at, p.id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Source {
                    ref_id: row.try_get("id")?,
                    section_id: row.try_get("section_id")?,
                    pinned: false,
                })
            })
            .collect::<laravel::Result<Vec<_>>>()
            .map(Some)
    }
}

pub struct LiveSessionActivity;

impl Activity for LiveSessionActivity {
    const KEY: &'static str = "live_session";
    const LABEL: &'static str = "Live session";
    const DESCRIPTION: &'static str = "A scheduled video class with a join link, calendar invite and attendance.";
    const ICON: &'static str = "video";
    const SIGNALS: &'static [Signal] = &[Signal::Attendance];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.attendance = true)
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        let rows = db::query!(
            "SELECT id, title, starts_at, status FROM live_sessions WHERE course_id = {course_id} AND id IN ({...ref_ids})"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                let starts_at: Timestamp = row.try_get("starts_at")?;
                let status: String = row.try_get("status")?;
                Ok((
                    row.try_get("id")?,
                    Summary {
                        title: row.try_get("title")?,
                        detail: Some(starts_at.strftime("%-d %b %Y, %H:%M UTC").to_string()),
                        hidden: status == "cancelled",
                    },
                ))
            })
            .collect()
    }

    fn learner_url(course: &Course, _ref_id: Option<i64>) -> String {
        format!("/learn/{}/live-sessions", course.slug)
    }

    fn teacher_url(course: &Course, _ref_id: Option<i64>) -> Option<String> {
        Some(format!("/dashboard/courses/{}/live-sessions", course.slug))
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT a.user_id, a.live_session_id, a.attended FROM live_session_attendances a
             JOIN live_sessions s ON s.id = a.live_session_id
             WHERE s.course_id = {course_id} AND a.user_id IN ({...user_ids}) AND a.live_session_id IN ({...ref_ids})"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Evidence {
                    user_id: row.try_get("user_id")?,
                    ref_id: Some(row.try_get("live_session_id")?),
                    viewed: true,
                    attended: row.try_get("attended")?,
                    ..Evidence::default()
                })
            })
            .collect()
    }

    async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        let ids = db::query!("SELECT id FROM live_sessions WHERE course_id = {course_id} ORDER BY starts_at, id")
            .select_as::<i64>()
            .await?;

        Ok(Some(
            ids.into_iter()
                .map(|ref_id| Source {
                    ref_id,
                    section_id: None,
                    pinned: false,
                })
                .collect(),
        ))
    }
}

/// A course discussion space as an activity: it opens the course discussions and completes once
/// the learner has posted enough.
pub struct ForumActivity;

impl Activity for ForumActivity {
    const KEY: &'static str = "forum";
    const LABEL: &'static str = "Discussion forum";
    const DESCRIPTION: &'static str = "Point learners at the course discussions and track their participation.";
    const ICON: &'static str = "messages-square";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Posts];
    const CREATION: Creation = Creation::Inline;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.posts = Some(1))
    }

    async fn summaries(_course_id: i64, _ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        Ok(HashMap::new())
    }

    fn learner_url(course: &Course, _ref_id: Option<i64>) -> String {
        format!("/learn/{}/discussions", course.slug)
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, _ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT p.author_id, COUNT(*) AS posts FROM discussion_posts p
             JOIN discussion_threads t ON t.id = p.discussion_thread_id
             WHERE t.course_id = {course_id} AND p.author_id IN ({...user_ids}) AND p.status = 'visible'
             GROUP BY p.author_id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Evidence {
                    user_id: row.try_get("author_id")?,
                    ref_id: None,
                    posts: row.try_get("posts")?,
                    ..Evidence::default()
                })
            })
            .collect()
    }
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
