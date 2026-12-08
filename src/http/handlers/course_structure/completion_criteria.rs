use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{ValidatesRequest, invalid};

use super::activity_settings::restriction_options;
use super::{authorize, authorize_request, course_summary};
use crate::actions::activities::criteria::{Aggregation, Criteria};
use crate::actions::learning;
use crate::models::{Course, CourseModule, Enrollment, EnrollmentStatus, User};

/// The course completion criteria editor.
pub async fn edit(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize(&user, &course).await?;
    let options = restriction_options(&course, None).await?;
    let criteria = Criteria::of(&course);

    Ok(inertia::render(
        "course_structure/CompletionCriteria",
        props! {
            course => course_summary(&course),
            criteria,
            modules => options.modules,
        },
    ))
}

#[laravel::input]
pub struct CriteriaForm {
    #[serde(default)]
    pub custom: bool,
    #[validate(required, one_of("all", "any"))]
    pub aggregation: String,
    #[validate(max_items(500))]
    #[serde(default)]
    pub activities: Vec<i64>,
    #[validate(required, one_of("all", "any"))]
    pub activity_aggregation: String,
    #[validate(min_value(0), max_value(100))]
    pub min_grade: Option<f64>,
    pub complete_on: Option<Timestamp>,
    #[validate(min_value(1), max_value(3650))]
    pub duration_days: Option<i64>,
    #[serde(default)]
    pub self_completion: bool,
    #[serde(default)]
    pub teacher_mark: bool,
}

impl ValidatesRequest for CriteriaForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Saves criteria (or clears them to fall back to the default rules), then re-evaluates active
/// learners so anyone who already qualifies completes now. Completion stays sticky.
pub async fn update(mut course: Course, Valid(input): Valid<CriteriaForm>) -> laravel::Result<Redirect> {
    let criteria = if input.custom {
        let known = CourseModule::query()
            .filter(CourseModule::course_id.eq(course.id))
            .pluck(CourseModule::id)
            .await?;
        if input.activities.iter().any(|id| !known.contains(id)) {
            invalid!(activities => "Choose activities from this course.");
        }
        let criteria = Criteria {
            aggregation: aggregation(&input.aggregation),
            activities: input.activities,
            activity_aggregation: aggregation(&input.activity_aggregation),
            min_grade: input.min_grade,
            complete_on: input.complete_on,
            duration_days: input.duration_days,
            self_completion: input.self_completion,
            teacher_mark: input.teacher_mark,
        };
        if criteria.is_empty() {
            invalid!(aggregation => "Turn on at least one criterion, or use the default rules.");
        }
        Some(serde_json::to_value(&criteria).map_err(laravel::Error::from)?)
    } else {
        None
    };

    update!(course {
        completion_criteria: criteria
    })
    .await?;

    let learners = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id) & Enrollment::status.eq(EnrollmentStatus::Active))
        .with(Enrollment::user)
        .get()
        .await?;
    for enrollment in &learners {
        learning::evaluate_completion(&enrollment.user, &course).await?;
    }
    inertia::flash("toast", "Completion criteria saved.")?;

    Ok(redirect!(edit, &course))
}

fn aggregation(value: &str) -> Aggregation {
    match value {
        "any" => Aggregation::Any,
        _ => Aggregation::All,
    }
}
