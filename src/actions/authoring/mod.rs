pub mod curriculum;
pub mod lifecycle;
pub mod media;
pub mod readiness;
pub mod targeting;
pub mod template_resets;
pub mod templates;
pub mod transfer;

use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Course, CourseSection, Lesson, Organization, OrganizationMembership, OrganizationRole, User};

#[derive(Debug, Serialize)]
pub struct OrganizationOption {
    pub id: i64,
    pub name: String,
}

/// Organisations the user may create or move courses into.
pub async fn authorable_organizations(user: &User) -> laravel::Result<Vec<OrganizationOption>> {
    let organizations = if user.is_admin() {
        Organization::query().order_by(Organization::name).get().await?
    } else {
        let ids = OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .filter(OrganizationMembership::role.is_in([
                OrganizationRole::Owner,
                OrganizationRole::Admin,
                OrganizationRole::Instructor,
            ]))
            .pluck(OrganizationMembership::organization_id)
            .await?;

        Organization::query()
            .filter(Organization::id.is_in(ids))
            .order_by(Organization::name)
            .get()
            .await?
    };

    Ok(organizations
        .into_iter()
        .map(|organization| OrganizationOption {
            id: organization.id,
            name: organization.name,
        })
        .collect())
}

/// Rejects an organisation the user can't author courses for, as a field error on `organization_id`.
pub async fn ensure_can_author_for(user: &User, organization_id: Option<i64>) -> laravel::Result<()> {
    let Some(organization_id) = organization_id else {
        return Ok(());
    };

    if user.is_admin() || OrganizationMembership::can_manage_courses(organization_id, user.id).await? {
        return Ok(());
    }

    invalid!(organization_id => "You can't create courses for that organisation.");
}

/// URL-safe ASCII slug; falls back to `fallback` when the text has no slug-able characters.
pub fn slugify(text: &str, fallback: &str) -> String {
    let slug = text.ascii().slug();
    let slug: String = slug.chars().take(120).collect();
    let slug = slug.trim_matches('-').to_owned();

    if slug.is_empty() { fallback.to_owned() } else { slug }
}

pub fn is_safe_slug(slug: &str) -> bool {
    !slug.is_empty()
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Returns `base` if unused, otherwise the first free `base-N` course slug.
pub async fn unique_course_slug(base: &str) -> laravel::Result<String> {
    let base = slugify(base, "course");
    let taken = Course::query()
        .filter(Course::slug.eq(base.as_str()) | Course::slug.starts_with(format!("{base}-")))
        .pluck(Course::slug)
        .await?;

    Ok(first_free(&base, &taken))
}

/// Returns `base` if unused within the section, otherwise the first free `base-N` lesson slug.
pub async fn unique_lesson_slug(section_id: i64, base: &str, ignore: Option<i64>) -> laravel::Result<String> {
    let base = slugify(base, "lesson");
    let taken = Lesson::query()
        .filter(Lesson::section_id.eq(section_id))
        .filter(Lesson::slug.eq(base.as_str()) | Lesson::slug.starts_with(format!("{base}-")))
        .filter(match ignore {
            Some(id) => Lesson::id.ne(id),
            None => Lesson::id.gt(0),
        })
        .pluck(Lesson::slug)
        .await?;

    Ok(first_free(&base, &taken))
}

fn first_free(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|slug| slug == base) {
        return base.to_owned();
    }

    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_else(|| base.to_owned())
}

/// Finds a section only if it belongs to the course, so foreign ids behave like missing records.
pub async fn section_of(course: &Course, section_id: i64) -> laravel::Result<CourseSection> {
    CourseSection::query()
        .filter(CourseSection::id.eq(section_id) & CourseSection::course_id.eq(course.id))
        .first_or_fail()
        .await
}

/// Finds a lesson only if it lives in one of the course's sections.
pub async fn lesson_of(course: &Course, lesson_id: i64) -> laravel::Result<Lesson> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .select_column(CourseSection::id);

    Lesson::query()
        .filter(Lesson::id.eq(lesson_id) & Lesson::section_id.is_in(sections))
        .first_or_fail()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_ascii_and_url_safe() {
        assert_eq!(slugify("Café Basics 101!", "course"), "cafe-basics-101");
        assert_eq!(slugify("!!!", "course"), "course");
        assert!(is_safe_slug("intro-to-rust"));
        assert!(!is_safe_slug("Intro"));
        assert!(!is_safe_slug("a--b"));
    }

    #[test]
    fn first_free_appends_the_lowest_unused_suffix() {
        let taken = vec!["intro".to_owned(), "intro-2".to_owned()];
        assert_eq!(first_free("intro", &taken), "intro-3");
        assert_eq!(first_free("other", &taken), "other");
    }
}
