//! Outline registration for the collaborative activity kinds.

use std::collections::HashMap;

use laravel::db;

use crate::actions::activities::completion::Rule;
use crate::actions::activities::{Activity, Creation, Evidence, Signal, Source, Summary};
use crate::models::Course;

pub struct WorkshopActivity;
pub struct GlossaryActivity;
pub struct WikiActivity;
pub struct ChoiceActivity;
pub struct FeedbackActivity;
pub struct DatabaseActivity;
pub struct H5pActivity;

macro_rules! collaborative_kind {
    ($key:literal) => {
        async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
            summaries_of($key, course_id, ref_ids).await
        }

        fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
            format!(
                "/learn/{}/{}/{}",
                course.slug,
                super::segment($key),
                ref_id.unwrap_or_default()
            )
        }

        fn teacher_url(course: &Course, ref_id: Option<i64>) -> Option<String> {
            Some(match ref_id {
                Some(id) => format!("/dashboard/courses/{}/collaboration/{id}", course.slug),
                None => format!(
                    "/dashboard/courses/{}/collaboration/create?kind={}",
                    course.slug, $key
                ),
            })
        }

        async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
            sources_of($key, course_id).await
        }

        async fn relocate(ref_id: i64, section_id: i64) -> laravel::Result<()> {
            db::query!("UPDATE collaborative_activities SET section_id = {section_id} WHERE id = {ref_id}")
                .update()
                .await?;
            Ok(())
        }
    };
}

impl Activity for WorkshopActivity {
    const KEY: &'static str = "workshop";
    const LABEL: &'static str = "Workshop";
    const DESCRIPTION: &'static str = "Learners submit work, then assess each other's against your criteria.";
    const ICON: &'static str = "users-round";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Native, Signal::Grade];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.native = true)
    }

    collaborative_kind!("workshop");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT s.author_id AS user_id, s.activity_id FROM workshop_submissions s
             JOIN collaborative_activities a ON a.id = s.activity_id
             WHERE a.course_id = {course_id} AND s.activity_id IN ({...ref_ids}) AND s.author_id IN ({...user_ids})
               AND NOT s.example"
        )
        .select()
        .await?;
        let mut evidence = with_grades(course_id, &user_ids, &ref_ids).await?;
        for row in rows {
            let key = (row.try_get::<i64>("activity_id")?, row.try_get::<i64>("user_id")?);
            entry(&mut evidence, key).native_complete = true;
        }
        Ok(evidence.into_values().collect())
    }
}

impl Activity for GlossaryActivity {
    const KEY: &'static str = "glossary";
    const LABEL: &'static str = "Glossary";
    const DESCRIPTION: &'static str = "A shared list of terms and definitions that can link itself into lessons.";
    const ICON: &'static str = "book-a";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Entries, Signal::Grade];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.view = true)
    }

    collaborative_kind!("glossary");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT e.author_id AS user_id, e.activity_id, COUNT(*) AS entries FROM glossary_entries e
             JOIN collaborative_activities a ON a.id = e.activity_id
             WHERE a.course_id = {course_id} AND e.activity_id IN ({...ref_ids}) AND e.author_id IN ({...user_ids})
               AND e.approved
             GROUP BY e.author_id, e.activity_id"
        )
        .select()
        .await?;
        counted(course_id, user_ids, ref_ids, rows).await
    }
}

impl Activity for WikiActivity {
    const KEY: &'static str = "wiki";
    const LABEL: &'static str = "Wiki";
    const DESCRIPTION: &'static str = "Linked pages learners write together, with full history.";
    const ICON: &'static str = "notebook-pen";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Entries];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.view = true)
    }

    collaborative_kind!("wiki");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT v.author_id AS user_id, w.activity_id, COUNT(*) AS entries FROM wiki_versions v
             JOIN wiki_pages p ON p.id = v.page_id
             JOIN wiki_subwikis w ON w.id = p.subwiki_id
             JOIN collaborative_activities a ON a.id = w.activity_id
             WHERE a.course_id = {course_id} AND w.activity_id IN ({...ref_ids}) AND v.author_id IN ({...user_ids})
             GROUP BY v.author_id, w.activity_id"
        )
        .select()
        .await?;
        counted(course_id, user_ids, ref_ids, rows).await
    }
}

impl Activity for ChoiceActivity {
    const KEY: &'static str = "choice";
    const LABEL: &'static str = "Choice";
    const DESCRIPTION: &'static str = "Ask one question and let learners pick from your options.";
    const ICON: &'static str = "list-checks";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Native];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.native = true)
    }

    collaborative_kind!("choice");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT DISTINCT c.user_id, c.activity_id FROM choice_answers c
             JOIN collaborative_activities a ON a.id = c.activity_id
             WHERE a.course_id = {course_id} AND c.activity_id IN ({...ref_ids}) AND c.user_id IN ({...user_ids})"
        )
        .select()
        .await?;
        native(rows)
    }
}

impl Activity for FeedbackActivity {
    const KEY: &'static str = "feedback";
    const LABEL: &'static str = "Feedback";
    const DESCRIPTION: &'static str = "Build your own survey and see the results charted.";
    const ICON: &'static str = "message-square-text";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Native];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.native = true)
    }

    collaborative_kind!("feedback");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT c.user_id, c.activity_id FROM feedback_completions c
             JOIN collaborative_activities a ON a.id = c.activity_id
             WHERE a.course_id = {course_id} AND c.activity_id IN ({...ref_ids}) AND c.user_id IN ({...user_ids})
               AND c.submissions > 0"
        )
        .select()
        .await?;
        native(rows)
    }
}

impl Activity for DatabaseActivity {
    const KEY: &'static str = "database";
    const LABEL: &'static str = "Database";
    const DESCRIPTION: &'static str = "Learners add records to a collection you design, then search and rate them.";
    const ICON: &'static str = "database";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Entries, Signal::Grade];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.entries = Some(1))
    }

    collaborative_kind!("database");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT e.user_id, e.activity_id, COUNT(*) AS entries FROM database_entries e
             JOIN collaborative_activities a ON a.id = e.activity_id
             WHERE a.course_id = {course_id} AND e.activity_id IN ({...ref_ids}) AND e.user_id IN ({...user_ids})
               AND e.approved
             GROUP BY e.user_id, e.activity_id"
        )
        .select()
        .await?;
        counted(course_id, user_ids, ref_ids, rows).await
    }
}

impl Activity for H5pActivity {
    const KEY: &'static str = "h5p";
    const LABEL: &'static str = "H5P interactive content";
    const DESCRIPTION: &'static str = "Upload an .h5p package; scores and completion are recorded.";
    const ICON: &'static str = "sparkles";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Native, Signal::Grade, Signal::Pass];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::automatic(|rule| rule.native = true)
    }

    collaborative_kind!("h5p");

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT t.user_id, t.activity_id, t.completed, t.success FROM h5p_attempts t
             JOIN collaborative_activities a ON a.id = t.activity_id
             WHERE a.course_id = {course_id} AND t.activity_id IN ({...ref_ids}) AND t.user_id IN ({...user_ids})"
        )
        .select()
        .await?;
        let mut evidence = with_grades(course_id, &user_ids, &ref_ids).await?;
        for row in rows {
            let key = (row.try_get::<i64>("activity_id")?, row.try_get::<i64>("user_id")?);
            let item = entry(&mut evidence, key);
            item.viewed = true;
            item.native_complete = row.try_get("completed")?;
            item.passed = row.try_get("success")?;
        }
        Ok(evidence.into_values().collect())
    }
}

async fn summaries_of(kind: &str, course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
    let rows = db::query!(
        "SELECT id, title, closes_at, settings FROM collaborative_activities
         WHERE course_id = {course_id} AND kind = {kind} AND id IN ({...ref_ids})"
    )
    .select()
    .await?;

    rows.into_iter()
        .map(|row| {
            let settings: serde_json::Value = row.try_get("settings")?;
            let closes: Option<laravel::time::Timestamp> = row.try_get("closes_at")?;
            let detail = match kind {
                "workshop" => settings["phase"]
                    .as_str()
                    .map(|phase| format!("Phase: {}", super::workshop::phase_label(phase))),
                _ => closes.map(|closes| format!("Closes {}", closes.strftime("%-d %b %Y"))),
            };
            Ok((
                row.try_get("id")?,
                Summary {
                    title: row.try_get("title")?,
                    detail,
                    hidden: false,
                },
            ))
        })
        .collect()
}

async fn sources_of(kind: &str, course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
    let rows = db::query!(
        "SELECT id, section_id FROM collaborative_activities WHERE course_id = {course_id} AND kind = {kind}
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

type Keyed = HashMap<(i64, i64), Evidence>;

fn entry(map: &mut Keyed, (activity_id, user_id): (i64, i64)) -> &mut Evidence {
    map.entry((activity_id, user_id)).or_insert_with(|| Evidence {
        user_id,
        ref_id: Some(activity_id),
        ..Evidence::default()
    })
}

/// Grades the activity wrote into its gradebook item, as evidence.
async fn with_grades(course_id: i64, user_ids: &[i64], ref_ids: &[i64]) -> laravel::Result<Keyed> {
    let rows = db::query!(
        "SELECT s.user_id, a.id AS activity_id, s.score FROM assessment_submissions s
         JOIN collaborative_activities a ON a.assessment_id = s.assessment_id
         WHERE a.course_id = {course_id} AND a.id IN ({...ref_ids}) AND s.user_id IN ({...user_ids})
           AND s.status <> 'submitted'"
    )
    .select()
    .await?;
    let mut map = Keyed::new();
    for row in rows {
        let key = (row.try_get::<i64>("activity_id")?, row.try_get::<i64>("user_id")?);
        entry(&mut map, key).grade = Some(f64::from(row.try_get::<i32>("score")?));
    }
    Ok(map)
}

async fn counted(
    course_id: i64,
    user_ids: Vec<i64>,
    ref_ids: Vec<i64>,
    rows: Vec<laravel::db::AnyRow>,
) -> laravel::Result<Vec<Evidence>> {
    let mut evidence = with_grades(course_id, &user_ids, &ref_ids).await?;
    for row in rows {
        let key = (row.try_get::<i64>("activity_id")?, row.try_get::<i64>("user_id")?);
        entry(&mut evidence, key).entries = row.try_get("entries")?;
    }
    Ok(evidence.into_values().collect())
}

fn native(rows: Vec<laravel::db::AnyRow>) -> laravel::Result<Vec<Evidence>> {
    rows.into_iter()
        .map(|row| {
            Ok(Evidence {
                user_id: row.try_get("user_id")?,
                ref_id: Some(row.try_get("activity_id")?),
                viewed: true,
                native_complete: true,
                ..Evidence::default()
            })
        })
        .collect()
}
