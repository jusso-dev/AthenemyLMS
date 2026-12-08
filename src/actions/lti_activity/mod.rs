//! LTI 1.3 resource links as outline activities, so they sit in sections, obey restrict access and
//! count towards completion like every other kind.

use std::collections::HashMap;

use laravel::db;
use laravel::model::update;

use crate::actions::activities::completion::Rule;
use crate::actions::activities::{Activity, Creation, Evidence, Signal, Source, Summary};
use crate::models::{Course, LtiLink};

pub struct LtiActivity;

impl Activity for LtiActivity {
    const KEY: &'static str = "lti";
    const LABEL: &'static str = "External tool (LTI)";
    const DESCRIPTION: &'static str = "Launch an LTI 1.3 tool; grades it sends back land in the gradebook.";
    const ICON: &'static str = "plug";
    const SIGNALS: &'static [Signal] = &[Signal::View, Signal::Grade];
    const CREATION: Creation = Creation::Screen;

    fn default_completion() -> Rule {
        Rule::manual()
    }

    async fn summaries(course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        let rows = db::query!(
            "SELECT l.id, l.title, t.name AS tool FROM lti_links l JOIN lti_tools t ON t.id = l.lti_tool_id
             WHERE l.course_id = {course_id} AND l.id IN ({...ref_ids})"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok((
                    row.try_get("id")?,
                    Summary {
                        title: row.try_get("title")?,
                        detail: Some(row.try_get::<String>("tool")?),
                        hidden: false,
                    },
                ))
            })
            .collect()
    }

    fn learner_url(course: &Course, ref_id: Option<i64>) -> String {
        format!("/learn/{}/tools/{}", course.slug, ref_id.unwrap_or_default())
    }

    fn teacher_url(course: &Course, _ref_id: Option<i64>) -> Option<String> {
        Some(format!("/dashboard/courses/{}/lti", course.slug))
    }

    async fn evidence(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> laravel::Result<Vec<Evidence>> {
        let rows = db::query!(
            "SELECT s.user_id, li.lti_link_id, MAX(s.score_given / NULLIF(s.score_maximum, 0) * 100) AS grade
             FROM lti_scores s JOIN lti_line_items li ON li.id = s.lti_line_item_id
             WHERE li.course_id = {course_id} AND li.lti_link_id IN ({...ref_ids}) AND s.user_id IN ({...user_ids})
               AND s.score_given IS NOT NULL
             GROUP BY s.user_id, li.lti_link_id"
        )
        .select()
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Evidence {
                    user_id: row.try_get("user_id")?,
                    ref_id: row.try_get("lti_link_id")?,
                    grade: row.try_get("grade")?,
                    ..Default::default()
                })
            })
            .collect()
    }

    async fn sources(course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        let rows =
            db::query!("SELECT id, section_id FROM lti_links WHERE course_id = {course_id} ORDER BY position, id")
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
        if let Some(mut link) = LtiLink::find(ref_id).await?
            && link.section_id != Some(section_id)
        {
            update!(link {
                section_id: Some(section_id)
            })
            .await?;
        }
        Ok(())
    }
}
