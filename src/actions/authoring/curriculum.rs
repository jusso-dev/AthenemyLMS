use std::collections::BTreeSet;

use laravel::db;
use laravel::model::update;
use laravel::validation::invalid;

use crate::actions::authoring;
use crate::models::{Course, CourseSection, Lesson};

/// One section's place in the outline with its lessons in order.
pub struct Placement {
    pub section_id: i64,
    pub lesson_ids: Vec<i64>,
}

/// Rewrites section and lesson positions (and lesson sections) to match `placements` exactly.
///
/// The submitted outline must name every section and lesson of the course exactly once, so a
/// stale or forged request can't drop lessons or pull in another course's records.
pub async fn apply_order(course: &Course, placements: Vec<Placement>) -> laravel::Result<()> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .pluck(CourseSection::id)
        .await?;
    let lessons = Lesson::query()
        .filter(Lesson::section_id.is_in(sections.clone()))
        .pluck(Lesson::id)
        .await?;

    let submitted_sections: Vec<i64> = placements.iter().map(|placement| placement.section_id).collect();
    let submitted_lessons: Vec<i64> = placements
        .iter()
        .flat_map(|placement| placement.lesson_ids.clone())
        .collect();

    if !same_members(&sections, &submitted_sections) || !same_members(&lessons, &submitted_lessons) {
        invalid!(sections => "The outline changed since you loaded it. Refresh and try again.");
    }

    let mut current = Lesson::query()
        .filter(Lesson::id.is_in(submitted_lessons))
        .get()
        .await?;

    db::transaction(async |_| {
        for (section_position, placement) in placements.iter().enumerate() {
            let section_position = section_position as i32;
            let section_id = placement.section_id;
            update!(CourseSection::query().filter(CourseSection::id.eq(section_id)) {
                position: section_position,
            })
            .await?;

            for (lesson_position, lesson_id) in placement.lesson_ids.iter().enumerate() {
                let lesson_position = lesson_position as i32;
                let Some(lesson) = current.iter_mut().find(|lesson| lesson.id == *lesson_id) else {
                    continue;
                };

                if lesson.section_id == section_id {
                    update!(lesson {
                        position: lesson_position
                    })
                    .await?;
                } else {
                    let slug = authoring::unique_lesson_slug(section_id, &lesson.slug, Some(lesson.id)).await?;
                    update!(lesson {
                        section_id,
                        slug,
                        position: lesson_position,
                    })
                    .await?;
                }
            }
        }

        Ok(())
    })
    .await
}

pub async fn next_section_position(course_id: i64) -> laravel::Result<i32> {
    let max: Option<i32> = CourseSection::query()
        .filter(CourseSection::course_id.eq(course_id))
        .max(CourseSection::position)
        .await?;

    Ok(max.map_or(0, |position| position + 1))
}

pub async fn next_lesson_position(section_id: i64) -> laravel::Result<i32> {
    let max: Option<i32> = Lesson::query()
        .filter(Lesson::section_id.eq(section_id))
        .max(Lesson::position)
        .await?;

    Ok(max.map_or(0, |position| position + 1))
}

pub fn same_members(expected: &[i64], submitted: &[i64]) -> bool {
    let unique: BTreeSet<i64> = submitted.iter().copied().collect();

    unique.len() == submitted.len() && unique == expected.iter().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::same_members;

    #[test]
    fn outlines_must_name_every_record_once() {
        assert!(same_members(&[1, 2, 3], &[3, 1, 2]));
        assert!(!same_members(&[1, 2, 3], &[1, 2]));
        assert!(!same_members(&[1, 2], &[1, 2, 2]));
        assert!(!same_members(&[1, 2], &[1, 9]));
    }
}
