use app::actions::automations::scans;
use app::actions::{invitations, learning};
use app::models::{
    AuditLog, Certificate, Cohort, CohortMembership, Course, CourseSection, Enrollment, EnrollmentStatus,
    LearningEvent, Lesson, LessonProgress, Organization, OrganizationInvitation, OrganizationMembership,
    OrganizationRole, User,
};
use app::seeders;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn member(organization: &Organization, role: OrganizationRole) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role
    })
    .await?;

    Ok(user)
}

async fn adopted(organization: &Organization) -> laravel::Result<Course> {
    Ok(Course::query()
        .filter(Course::organization_id.eq(organization.id))
        .filter(Course::source_template_id.eq("phishing-awareness"))
        .first()
        .await?
        .expect("adopted course"))
}

const ADOPT: &str = "/dashboard/library/phishing-awareness/adoptions";

#[laravel::test]
async fn using_a_required_template_enrols_existing_members_with_a_due_date(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Admin).await?;
    let learner = member(&organization, OrganizationRole::Member).await?;
    let outsider = User::factory().create().await?;
    let organization_id = organization.id.to_string();

    app.post(ADOPT)
        .acting_as(&admin)
        .form([
            ("organization_id", organization_id.as_str()),
            ("required", "1"),
            ("due_days", "14"),
        ])
        .await
        .assert_redirect();

    let course = adopted(&organization).await?;
    assert_eq!(course.required_due_days, Some(14));
    let enrollment = Enrollment::find_for(learner.id, course.id)
        .await?
        .expect("learner enrolled");
    assert_eq!(enrollment.method, "organization");
    let due = enrollment.due_at.expect("due date");
    assert!((13..=14).contains(&due.diff_in_days(&laravel::now().timestamp()).abs()));
    assert!(Enrollment::find_for(admin.id, course.id).await?.is_some());
    assert!(Enrollment::find_for(outsider.id, course.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn targeted_courses_only_enrol_matching_roles_and_cohorts(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Owner).await?;
    let instructor = member(&organization, OrganizationRole::Instructor).await?;
    let learner = member(&organization, OrganizationRole::Member).await?;
    let cohort_learner = member(&organization, OrganizationRole::Member).await?;
    let other = create!(Course::factory() { organization_id: Some(organization.id) }).await?;
    let cohort = create!(Cohort {
        organization_id: Some(organization.id),
        course_id: other.id,
        name: "Night shift",
        status: "active",
    })
    .await?;
    create!(CohortMembership {
        cohort_id: cohort.id,
        user_id: cohort_learner.id
    })
    .await?;
    let (organization_id, cohort_id) = (organization.id.to_string(), cohort.id.to_string());

    app.post(ADOPT)
        .acting_as(&admin)
        .form([
            ("organization_id", organization_id.as_str()),
            ("required", "1"),
            ("auto_enroll_future_members", "1"),
            ("target_roles[]", "instructor"),
            ("target_cohort_ids[]", cohort_id.as_str()),
        ])
        .await
        .assert_redirect();

    let course = adopted(&organization).await?;
    assert!(Enrollment::find_for(instructor.id, course.id).await?.is_some());
    assert!(Enrollment::find_for(cohort_learner.id, course.id).await?.is_some());
    assert!(Enrollment::find_for(learner.id, course.id).await?.is_none());
    assert!(Enrollment::find_for(admin.id, course.id).await?.is_none());

    let joining_member = User::factory().create().await?;
    invitations::auto_enroll(organization.id, &joining_member, OrganizationRole::Member).await?;
    assert!(Enrollment::find_for(joining_member.id, course.id).await?.is_none());
    let joining_instructor = User::factory().create().await?;
    invitations::auto_enroll(organization.id, &joining_instructor, OrganizationRole::Instructor).await?;
    assert!(Enrollment::find_for(joining_instructor.id, course.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn org_wide_required_courses_still_enrol_everyone_who_joins(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let course = create!(Course::factory() {
        organization_id: Some(organization.id),
        required_for_members: true,
    })
    .await?;
    let user = User::factory().create().await?;
    let invitation = create!(OrganizationInvitation {
        organization_id: organization.id,
        email: user.email.as_str(),
        role: OrganizationRole::Member,
        token: "tok",
        invited_by_id: user.id,
        expires_at: (laravel::now() + 7.days()).timestamp(),
    })
    .await?;

    invitations::accept(invitation, &user).await?;

    assert!(Enrollment::find_for(user.id, course.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn admins_change_assignment_on_existing_courses(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Admin).await?;
    let learner = member(&organization, OrganizationRole::Member).await?;
    let course = create!(Course::factory() { organization_id: Some(organization.id) }).await?;

    app.put(format!("/dashboard/courses/{}/assignment", course.slug))
        .acting_as(&admin)
        .form([("required", "1"), ("auto_enroll_members", "1"), ("due_days", "7")])
        .await
        .assert_redirect();

    let course = Course::find_or_fail(course.id).await?;
    assert!(course.required_for_members);
    assert_eq!(course.required_due_days, Some(7));
    assert!(
        Enrollment::find_for(learner.id, course.id)
            .await?
            .expect("enrolled")
            .due_at
            .is_some()
    );

    app.put(format!("/dashboard/courses/{}/assignment", course.slug))
        .acting_as(&learner)
        .form([("required", "1")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn reset_from_template_previews_and_keeps_edits_and_enrolments(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Admin).await?;
    let learner = member(&organization, OrganizationRole::Member).await?;
    let organization_id = organization.id.to_string();
    app.post(ADOPT)
        .acting_as(&admin)
        .form([("organization_id", organization_id.as_str()), ("required", "1")])
        .await
        .assert_redirect();
    let course = adopted(&organization).await?;

    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .pluck(CourseSection::id)
        .await?;
    let mut lessons = Lesson::query()
        .filter(Lesson::section_id.is_in(sections))
        .order_by(Lesson::position.asc())
        .get()
        .await?;
    app.travel(1.minutes());
    let mut edited = lessons.remove(0);
    update!(edited {
        content: "Our own wording"
    })
    .await?;
    let removed = lessons.remove(0);
    let removed_title = removed.title.clone();
    removed.delete().await?;

    let url = format!("/dashboard/courses/{}/template-reset", course.slug);
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("authoring/Courses/TemplateReset")
        .equals("preview.lessons.0.state", "edited")
        .equals("preview.lessons.0.selected", false)
        .equals("preview.lessons.1.state", "missing")
        .equals("preview.lessons.1.selected", true)
        .equals("preview.lessons.2.state", "current");

    app.post(&url)
        .acting_as(&admin)
        .form([("lessons[]", "1")])
        .await
        .assert_invalid(&["confirmed"]);

    app.post(&url)
        .acting_as(&admin)
        .form([("lessons[]", "1"), ("confirmed", "1")])
        .await
        .assert_redirect();

    let edited = Lesson::find_or_fail(edited.id).await?;
    assert_eq!(edited.content.as_deref(), Some("Our own wording"));
    let restored = Lesson::query()
        .filter(Lesson::title.eq(removed_title.as_str()))
        .filter(Lesson::section_id.eq(edited.section_id))
        .exists()
        .await?;
    assert!(restored);
    assert!(Enrollment::find_for(learner.id, course.id).await?.is_some());

    app.post(&url)
        .acting_as(&admin)
        .form([("lessons[]", "0"), ("confirmed", "1")])
        .await
        .assert_redirect();
    assert_ne!(
        Lesson::find_or_fail(edited.id).await?.content.as_deref(),
        Some("Our own wording")
    );

    app.get(&url).acting_as(&learner).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_overdue_scan_emits_one_event_per_enrolment_per_day(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let course = create!(Course::factory() {
        organization_id: Some(organization.id),
        required_for_members: true,
    })
    .await?;
    let late = User::factory().create().await?;
    let on_time = User::factory().create().await?;
    let mut overdue = app::actions::enrollments::enroll(&late, &course, "organization").await?;
    update!(overdue {
        due_at: (laravel::now() - 2.days()).timestamp()
    })
    .await?;
    let mut upcoming = app::actions::enrollments::enroll(&on_time, &course, "organization").await?;
    update!(upcoming {
        due_at: (laravel::now() + 10.days()).timestamp()
    })
    .await?;

    assert_eq!(scans::overdue().await?, 1);
    scans::overdue().await?;
    let events = || {
        LearningEvent::query()
            .filter(LearningEvent::kind.eq("course.overdue"))
            .filter(LearningEvent::user_id.eq(late.id))
            .count()
    };
    assert_eq!(events().await?, 1);

    let event = LearningEvent::first_where(LearningEvent::kind.eq("course.overdue"))
        .await?
        .expect("event");
    assert_eq!(event.payload["required"], json!(true));
    assert_eq!(event.payload["days_overdue"], json!(2));

    app.travel(1.days());
    scans::overdue().await?;
    assert_eq!(events().await?, 2);

    let mut done = overdue.clone();
    update!(done {
        status: EnrollmentStatus::Completed
    })
    .await?;
    app.travel(1.days());
    assert_eq!(scans::overdue().await?, 0);

    Ok(())
}

#[laravel::test]
async fn teachers_reset_a_learners_progress_and_revoke_the_certificate(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Admin).await?;
    let course = create!(Course::factory().published() {
        organization_id: Some(organization.id),
        certificates_enabled: true,
    })
    .await?;
    let section = create!(CourseSection::factory() { course: &course }).await?;
    let lesson = create!(Lesson::factory() { section: &section }).await?;
    let learner = User::factory().create().await?;
    let enrollment = app::actions::enrollments::enroll(&learner, &course, "self").await?;

    learning::complete_lesson(&learner, &course, &lesson).await?;
    let first = Certificate::find_for(learner.id, course.id)
        .await?
        .expect("certificate");
    assert_eq!(
        Enrollment::find_or_fail(enrollment.id).await?.status,
        EnrollmentStatus::Completed
    );

    app.post(format!(
        "/dashboard/courses/{}/participants/{}/progress-reset",
        course.slug, enrollment.id
    ))
    .acting_as(&learner)
    .await
    .assert_not_found();

    app.post(format!(
        "/dashboard/courses/{}/participants/{}/progress-reset",
        course.slug, enrollment.id
    ))
    .acting_as(&admin)
    .await
    .assert_redirect();

    let reset = Enrollment::find_or_fail(enrollment.id).await?;
    assert_eq!(reset.status, EnrollmentStatus::Active);
    assert!(reset.completed_at.is_none());
    assert!(reset.progress_reset_at.is_some());
    assert!(
        LessonProgress::completed_lesson_ids(learner.id, course.id)
            .await?
            .is_empty()
    );
    assert!(Certificate::find_or_fail(first.id).await?.revoked_at.is_some());
    assert!(
        AuditLog::query()
            .filter(AuditLog::action.eq("enrollment.progress_reset"))
            .exists()
            .await?
    );

    app.travel(1.minutes());
    learning::complete_lesson(&learner, &course, &lesson).await?;
    let reissued = Certificate::find_or_fail(first.id).await?;
    assert!(reissued.revoked_at.is_none());
    assert_ne!(reissued.certificate_number, first.certificate_number);
    assert_eq!(
        Enrollment::find_or_fail(enrollment.id).await?.status,
        EnrollmentStatus::Completed
    );
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::kind.eq("course.completed"))
            .filter(LearningEvent::user_id.eq(learner.id))
            .count()
            .await?,
        2
    );

    Ok(())
}
