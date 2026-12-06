use app::actions::competencies::{self, Evidence};
use app::models::{
    Cohort, CohortMembership, Competency, CompetencyFramework, Course, Enrollment, LearningEvent, LearningPlan,
    LearningPlanTemplate, NotificationDelivery, Organization, OrganizationMembership, OrganizationRole, PlanStatus,
    User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

struct Fixture {
    organization: Organization,
    owner: User,
    learner: User,
    classmate: User,
    course: Course,
    first: Competency,
    second: Competency,
}

async fn fixture() -> laravel::Result<Fixture> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    let learner = create!(User::factory() { name: "Lena Learner" }).await?;
    let classmate = create!(User::factory() { name: "Cal Classmate" }).await?;
    for (user, role) in [
        (&owner, OrganizationRole::Owner),
        (&learner, OrganizationRole::Member),
        (&classmate, OrganizationRole::Member),
    ] {
        create!(OrganizationMembership {
            organization_id: organization.id,
            user_id: user.id,
            role
        })
        .await?;
    }
    let mut course = create!(Course::factory().published() { title: "Leadership basics" }).await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    for user in [&learner, &classmate] {
        create!(Enrollment {
            user_id: user.id,
            course_id: course.id
        })
        .await?;
    }
    let scale = competencies::default_scale(organization.id).await?;
    let framework = create!(CompetencyFramework {
        organization_id: organization.id,
        scale_id: scale.id,
        name: "Leadership",
        id_number: "LEAD",
    })
    .await?;
    let first = create!(Competency {
        framework_id: framework.id,
        short_name: "Delegation",
        id_number: "LEAD-1"
    })
    .await?;
    let second = create!(Competency {
        framework_id: framework.id,
        short_name: "Feedback",
        id_number: "LEAD-2",
        position: 1
    })
    .await?;
    create!(app::models::CourseCompetency {
        course_id: course.id,
        competency_id: first.id
    })
    .await?;

    Ok(Fixture {
        organization,
        owner,
        learner,
        classmate,
        course,
        first,
        second,
    })
}

async fn template(app: &Application, fixture: &Fixture) -> laravel::Result<LearningPlanTemplate> {
    app.post(format!(
        "/dashboard/learning-plans/templates?organization={}",
        fixture.organization.id
    ))
    .acting_as(&fixture.owner)
    .form([
        ("name", "New manager"),
        ("description", "First 90 days."),
        ("competency_ids[]", fixture.first.id.to_string().as_str()),
        ("competency_ids[]", fixture.second.id.to_string().as_str()),
    ])
    .await
    .assert_redirect();

    LearningPlanTemplate::query().first_or_fail().await
}

async fn plan_for(user: &User) -> laravel::Result<LearningPlan> {
    LearningPlan::query()
        .filter(LearningPlan::user_id.eq(user.id))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn templates_assigned_to_learners_complete_when_every_competency_is_proficient(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let template = template(&app, &fixture).await?;
    let assign = format!("/dashboard/learning-plans/templates/{}/assignments", template.id);

    app.post(&assign)
        .acting_as(&fixture.owner)
        .form([("user_ids[]", fixture.learner.id.to_string())])
        .await
        .assert_redirect();
    app.post(&assign)
        .acting_as(&fixture.owner)
        .form([("user_ids[]", fixture.learner.id.to_string())])
        .await
        .assert_redirect();
    assert_eq!(
        LearningPlan::query().count().await?,
        1,
        "assigning twice keeps one plan"
    );

    let mut plan = plan_for(&fixture.learner).await?;
    assert_eq!(plan.status, PlanStatus::Active);
    assert!(
        NotificationDelivery::query()
            .filter(NotificationDelivery::user_id.eq(fixture.learner.id))
            .filter(NotificationDelivery::template.eq("learning_plan_assigned"))
            .exists()
            .await?
    );
    app.get(format!("/dashboard/learning-plans/{}", plan.id))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("learning_plans/Plan")
        .equals("total", 2)
        .equals("proficient", 0)
        .equals("reviewer", false)
        .equals("rows.0.courses.0.title", "Leadership basics")
        .equals("rows.0.courses.0.enrolled", true);

    competencies::rate(
        fixture.learner.id,
        &fixture.first,
        Some(2),
        Evidence::manual(&fixture.owner, None),
    )
    .await?;
    plan = LearningPlan::find_or_fail(plan.id).await?;
    assert_eq!(plan.status, PlanStatus::Active);

    competencies::rate(
        fixture.learner.id,
        &fixture.second,
        Some(3),
        Evidence::manual(&fixture.owner, None),
    )
    .await?;
    plan = LearningPlan::find_or_fail(plan.id).await?;
    assert_eq!(plan.status, PlanStatus::Complete);
    assert!(plan.completed_at.is_some());
    let event = LearningEvent::query()
        .filter(LearningEvent::kind.eq("learning_plan.completed"))
        .first_or_fail()
        .await?;
    assert_eq!(event.user_id, Some(fixture.learner.id));
    assert_eq!(event.payload["competencies"], json!({ "proficient": 2, "total": 2 }));
    assert!(app::support::developer::is_event_type("learning_plan.completed"));

    app.get("/dashboard")
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("plans.0.status", "complete")
        .equals("plans.0.proficient", 2);

    Ok(())
}

#[laravel::test]
async fn cohort_assignments_reach_current_and_future_members(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let template = template(&app, &fixture).await?;
    let cohort = create!(Cohort {
        course_id: fixture.course.id,
        organization_id: fixture.organization.id,
        name: "Spring"
    })
    .await?;
    create!(CohortMembership {
        cohort_id: cohort.id,
        user_id: fixture.learner.id
    })
    .await?;

    app.post(format!(
        "/dashboard/learning-plans/templates/{}/assignments",
        template.id
    ))
    .acting_as(&fixture.owner)
    .form([("cohort_id", cohort.id.to_string())])
    .await
    .assert_redirect();
    assert!(plan_for(&fixture.learner).await.is_ok());
    assert!(plan_for(&fixture.classmate).await.is_err());

    app.post(format!(
        "/dashboard/courses/{}/cohorts/{}/members",
        fixture.course.slug, cohort.id
    ))
    .acting_as(&fixture.owner)
    .form([("user_id", fixture.classmate.id.to_string())])
    .await
    .assert_redirect();
    assert_eq!(plan_for(&fixture.classmate).await?.template_id, Some(template.id));

    Ok(())
}

#[laravel::test]
async fn plans_move_through_review_with_comments_and_ratings(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    app.post("/dashboard/plans")
        .acting_as(&fixture.owner)
        .form([
            ("organization_id", fixture.organization.id.to_string()),
            ("user_id", fixture.learner.id.to_string()),
            ("name", "Personal growth".into()),
            ("competency_ids[]", fixture.first.id.to_string()),
        ])
        .await
        .assert_redirect();
    let plan = plan_for(&fixture.learner).await?;
    assert_eq!(plan.status, PlanStatus::Draft);
    let url = format!("/dashboard/learning-plans/{}", plan.id);

    app.post(format!("{url}/review-request"))
        .acting_as(&fixture.classmate)
        .await
        .assert_not_found();
    app.post(format!("{url}/review-request"))
        .acting_as(&fixture.learner)
        .await
        .assert_redirect();
    let plan = LearningPlan::find_or_fail(plan.id).await?;
    assert_eq!(plan.status, PlanStatus::InReview);
    assert!(plan.review_requested_at.is_some());

    app.post(format!("{url}/comments"))
        .acting_as(&fixture.learner)
        .form([("body", "Ready when you are.")])
        .await
        .assert_redirect();
    app.post(format!("{url}/comments"))
        .acting_as(&fixture.classmate)
        .form([("body", "Hi")])
        .await
        .assert_not_found();

    app.post(format!("{url}/status"))
        .acting_as(&fixture.learner)
        .form([("status", "active")])
        .await
        .assert_forbidden();
    app.post(format!("{url}/status"))
        .acting_as(&fixture.owner)
        .form([("status", "complete")])
        .await
        .assert_invalid(&["status"]);
    app.post(format!("{url}/status"))
        .acting_as(&fixture.owner)
        .form([("status", "active")])
        .await
        .assert_redirect();
    let plan = LearningPlan::find_or_fail(plan.id).await?;
    assert_eq!(
        (plan.status, plan.reviewer_id),
        (PlanStatus::Active, Some(fixture.owner.id))
    );

    app.post(format!("{url}/ratings"))
        .acting_as(&fixture.owner)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.second.id.to_string()),
            ("rating", "2".into()),
        ])
        .await
        .assert_invalid(&["competency_id"]);
    app.post(format!("{url}/ratings"))
        .acting_as(&fixture.owner)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.first.id.to_string()),
            ("rating", "2".into()),
            ("note", "Delegated the launch well.".into()),
        ])
        .await
        .assert_redirect();
    assert_eq!(LearningPlan::find_or_fail(plan.id).await?.status, PlanStatus::Complete);

    app.get(&url)
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .component("learning_plans/Plan")
        .equals("reviewer", true)
        .equals("comments.0.body", "Ready when you are.")
        .equals("rows.0.evidence.0.note", "Delegated the launch well.");

    Ok(())
}

#[laravel::test]
async fn plans_and_templates_are_isolated_between_organizations(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let template = template(&app, &fixture).await?;
    app.post(format!(
        "/dashboard/learning-plans/templates/{}/assignments",
        template.id
    ))
    .acting_as(&fixture.owner)
    .form([("user_ids[]", fixture.learner.id.to_string())])
    .await
    .assert_redirect();
    let plan = plan_for(&fixture.learner).await?;

    let other = Organization::factory().create().await?;
    let outsider = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: other.id,
        user_id: outsider.id,
        role: OrganizationRole::Owner
    })
    .await?;
    app.post(format!(
        "/dashboard/learning-plans/templates/{}/assignments",
        template.id
    ))
    .acting_as(&fixture.owner)
    .form([("user_ids[]", outsider.id.to_string())])
    .await
    .assert_redirect();
    assert!(plan_for(&outsider).await.is_err(), "non-members never get a plan");

    app.get(format!("/dashboard/learning-plans/templates/{}", template.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/learning-plans/{}", plan.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("/dashboard/learning-plans/templates?organization={}", other.id))
        .acting_as(&outsider)
        .form([
            ("name", "Steal"),
            ("competency_ids[]", fixture.first.id.to_string().as_str()),
        ])
        .await
        .assert_invalid(&["competency_ids"]);

    let (_, raw) = app::actions::developer::create_api_key(
        &outsider,
        app::actions::developer::NewApiKey {
            organization_id: other.id,
            name: "Other",
            scopes: &["competencies:read".to_owned()],
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await?;
    app.get("/api/v1/learning-plans")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    let (_, own) = app::actions::developer::create_api_key(
        &fixture.owner,
        app::actions::developer::NewApiKey {
            organization_id: fixture.organization.id,
            name: "Own",
            scopes: &["competencies:read".to_owned()],
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await?;
    app.get(format!("/api/v1/learning-plans?user_id={}", fixture.learner.id))
        .token(&own)
        .await
        .assert_ok()
        .assert_json_path("data.0.name", "New manager")
        .assert_json_path("data.0.progress.total", 2);

    Ok(())
}
