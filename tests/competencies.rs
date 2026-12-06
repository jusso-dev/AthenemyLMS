use app::actions::competencies::{self, Evidence};
use app::actions::learning;
use app::models::{
    Assessment, AssessmentSubmission, BadgeAward, BadgeClass, Competency, CompetencyEvidence, CompetencyFramework,
    Course, CourseSection, Enrollment, Lesson, Organization, OrganizationMembership, OrganizationRole,
    SubmissionStatus, User, UserCompetency,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

struct Fixture {
    organization: Organization,
    owner: User,
    teacher: User,
    learner: User,
    course: Course,
    lessons: Vec<Lesson>,
    framework: CompetencyFramework,
    parent: Competency,
    child: Competency,
}

async fn fixture() -> laravel::Result<Fixture> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    let teacher = User::factory().instructor().create().await?;
    let learner = create!(User::factory() { name: "Lena Learner" }).await?;
    for (user, role) in [
        (&owner, OrganizationRole::Owner),
        (&teacher, OrganizationRole::Instructor),
        (&learner, OrganizationRole::Member),
    ] {
        create!(OrganizationMembership {
            organization_id: organization.id,
            user_id: user.id,
            role
        })
        .await?;
    }
    let mut course = create!(Course::factory().published() { instructor: &teacher, title: "Data skills" }).await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Only section"
    })
    .await?;
    let mut lessons = Vec::new();
    for position in 0..2 {
        lessons.push(
            create!(Lesson {
                section: &section,
                title: format!("Lesson {position}"),
                slug: format!("l-{position}"),
                position
            })
            .await?,
        );
    }
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;

    let scale = competencies::default_scale(organization.id).await?;
    let framework = create!(CompetencyFramework {
        organization_id: organization.id,
        scale_id: scale.id,
        name: "Digital skills",
        id_number: "DIG",
    })
    .await?;
    let parent = create!(Competency {
        framework_id: framework.id,
        short_name: "Working with data",
        id_number: "DIG-1",
        complete_when_children_proficient: true,
    })
    .await?;
    let child = create!(Competency {
        framework_id: framework.id,
        parent_id: parent.id,
        short_name: "Reading charts",
        id_number: "DIG-1.1",
        position: 1,
    })
    .await?;

    Ok(Fixture {
        organization,
        owner,
        teacher,
        learner,
        course,
        lessons,
        framework,
        parent,
        child,
    })
}

async fn rating(user: &User, competency: &Competency) -> laravel::Result<Option<UserCompetency>> {
    UserCompetency::query()
        .filter(UserCompetency::user_id.eq(user.id) & UserCompetency::competency_id.eq(competency.id))
        .first()
        .await
}

fn link_url(fixture: &Fixture) -> String {
    format!("/dashboard/courses/{}/competencies", fixture.course.slug)
}

#[laravel::test]
async fn completing_a_linked_course_rates_competencies_and_cascades_to_parents(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    app.post(link_url(&fixture))
        .acting_as(&fixture.teacher)
        .form([
            ("competency_id", fixture.child.id.to_string()),
            ("rule_outcome", "complete".into()),
        ])
        .await
        .assert_redirect();

    for lesson in &fixture.lessons {
        learning::complete_lesson(&fixture.learner, &fixture.course, lesson).await?;
    }

    let child = rating(&fixture.learner, &fixture.child).await?.expect("child rated");
    assert!(child.proficient);
    assert_eq!(child.rating, Some(2));
    assert!(child.rated_by_id.is_none());
    let parent = rating(&fixture.learner, &fixture.parent)
        .await?
        .expect("parent rated by rule");
    assert!(parent.proficient);
    app.assert_database_has(
        "competency_evidence",
        json!({ "user_id": fixture.learner.id, "competency_id": fixture.child.id, "kind": "course_completed", "course_id": fixture.course.id }),
    )
    .await;

    // Replays add no duplicate evidence...
    competencies::course_completed(fixture.learner.id, fixture.course.id).await?;
    let evidence = CompetencyEvidence::query()
        .filter(CompetencyEvidence::user_id.eq(fixture.learner.id) & CompetencyEvidence::kind.eq("course_completed"))
        .count()
        .await?;
    assert_eq!(evidence, 1);

    Ok(())
}

#[laravel::test]
async fn passing_a_linked_assessment_at_the_minimum_grade_rates_the_competency(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let assessment = create!(Assessment::factory() { course: &fixture.course, passing_score: 50 }).await?;
    app.post(link_url(&fixture))
        .acting_as(&fixture.teacher)
        .form([
            ("competency_id", fixture.child.id.to_string()),
            ("rule_outcome", "evidence".into()),
        ])
        .await
        .assert_redirect();
    app.post(format!(
        "/dashboard/courses/{}/competency-activities",
        fixture.course.slug
    ))
    .acting_as(&fixture.teacher)
    .form([
        ("competency_id", fixture.child.id.to_string()),
        ("assessment_id", assessment.id.to_string()),
        ("rule_outcome", "complete".into()),
        ("min_score", "80".into()),
    ])
    .await
    .assert_redirect();

    let low = create!(AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: fixture.learner.id,
        score: 60,
        passed: true,
        status: SubmissionStatus::Graded,
    })
    .await?;
    competencies::assessment_passed(fixture.learner.id, assessment.id, fixture.course.id, low.score).await?;
    assert!(rating(&fixture.learner, &fixture.child).await?.is_none());

    competencies::assessment_passed(fixture.learner.id, assessment.id, fixture.course.id, 90).await?;
    assert!(
        rating(&fixture.learner, &fixture.child)
            .await?
            .is_some_and(|rating| rating.proficient)
    );

    Ok(())
}

#[laravel::test]
async fn teachers_rate_learners_with_an_evidence_note_and_can_lower_a_rating(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    app.post(link_url(&fixture))
        .acting_as(&fixture.teacher)
        .form([
            ("competency_id", fixture.child.id.to_string()),
            ("rule_outcome", "evidence".into()),
        ])
        .await
        .assert_redirect();
    let url = format!("/dashboard/courses/{}/competency-ratings", fixture.course.slug);

    app.post(&url)
        .acting_as(&fixture.learner)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.child.id.to_string()),
            ("rating", "3".into()),
        ])
        .await
        .assert_forbidden();
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.child.id.to_string()),
            ("rating", "9".into()),
        ])
        .await
        .assert_invalid(&["rating"]);
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.child.id.to_string()),
            ("rating", "3".into()),
            ("note", "Explained a dashboard to the team.".into()),
        ])
        .await
        .assert_redirect();
    let rated = rating(&fixture.learner, &fixture.child).await?.unwrap();
    assert_eq!(
        (rated.rating, rated.proficient, rated.rated_by_id),
        (Some(3), true, Some(fixture.teacher.id))
    );
    app.assert_database_has(
        "competency_evidence",
        json!({ "kind": "manual_rating", "note": "Explained a dashboard to the team.", "actor_id": fixture.teacher.id }),
    )
    .await;

    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("competency_id", fixture.child.id.to_string()),
            ("rating", "1".into()),
        ])
        .await
        .assert_redirect();
    assert!(!rating(&fixture.learner, &fixture.child).await?.unwrap().proficient);

    // An automatic rule never overwrites a teacher's judgement downward or upward once proficient...
    competencies::rate(
        fixture.learner.id,
        &fixture.child,
        Some(3),
        Evidence::manual(&fixture.teacher, None),
    )
    .await?;
    competencies::course_completed(fixture.learner.id, fixture.course.id).await?;
    assert_eq!(rating(&fixture.learner, &fixture.child).await?.unwrap().rating, Some(3));

    app.get(link_url(&fixture))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("competencies/CourseCompetencies")
        .equals("breakdown.competencies.0.proficient", 1)
        .equals("breakdown.learners.0.name", "Lena Learner");

    Ok(())
}

#[laravel::test]
async fn proficiency_earns_competency_badges(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    app.post(format!("/dashboard/badges?organization={}", fixture.organization.id))
        .acting_as(&fixture.owner)
        .form([
            ("name", "Data reader"),
            ("description", "Reads charts."),
            (
                "criteria",
                &json!([{ "type": "competency_proficient", "competency_id": fixture.parent.id }]).to_string(),
            ),
            ("aggregation", "all"),
            ("status", "active"),
        ])
        .await
        .assert_redirect();

    competencies::rate(
        fixture.learner.id,
        &fixture.child,
        Some(2),
        Evidence::manual(&fixture.teacher, None),
    )
    .await?;

    let badge = BadgeClass::query()
        .filter(BadgeClass::name.eq("Data reader"))
        .first_or_fail()
        .await?;
    assert!(
        BadgeAward::query()
            .filter(BadgeAward::badge_class_id.eq(badge.id) & BadgeAward::user_id.eq(fixture.learner.id))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn frameworks_round_trip_through_moodle_csv(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let export = app
        .get(format!("/dashboard/competencies/{}/export", fixture.framework.id))
        .acting_as(&fixture.owner)
        .await;
    export.assert_ok().assert_download("competency-framework-DIG.csv");
    let csv = export.text();
    assert!(csv.starts_with("Parent ID number,ID number,Short name,Description,Description format,Scale values"));
    assert!(csv.contains("core_competency\\competency_rule_all"));

    let other = Organization::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: other.id,
        user_id: fixture.owner.id,
        role: OrganizationRole::Owner
    })
    .await?;
    app.post(format!("/dashboard/competencies/import?organization={}", other.id))
        .acting_as(&fixture.owner)
        .attach("file", Attachment::from_data(csv.clone().into_bytes(), "digital.csv"))
        .await
        .assert_redirect();

    let imported = CompetencyFramework::query()
        .filter(CompetencyFramework::organization_id.eq(other.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        (imported.name.as_str(), imported.id_number.as_str()),
        ("Digital skills", "DIG")
    );
    let tree = competencies::tree(imported.id).await?;
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].id_number, "DIG-1");
    assert!(tree[0].complete_when_children_proficient);
    assert_eq!(tree[1].parent_id, Some(tree[0].id));
    assert_eq!(tree[1].depth, 1);
    let scale = app::models::ProficiencyScale::find_or_fail(imported.scale_id).await?;
    let original = app::models::ProficiencyScale::find_or_fail(fixture.framework.scale_id).await?;
    assert_eq!(scale.scale_levels(), original.scale_levels());
    assert_eq!(scale.default_rating, original.default_rating);

    let reexport = app
        .get(format!("/dashboard/competencies/{}/export", imported.id))
        .acting_as(&fixture.owner)
        .await
        .text();
    let strip_ids = |text: &str| {
        text.lines()
            .map(|line| line.rsplitn(4, ',').skip(3).collect::<Vec<_>>().join(""))
            .collect::<Vec<_>>()
    };
    assert_eq!(strip_ids(&csv)[2..], strip_ids(&reexport)[2..]);

    app.post(format!("/dashboard/competencies/import?organization={}", other.id))
        .acting_as(&fixture.owner)
        .attach("file", Attachment::from_data(csv.into_bytes(), "again.csv"))
        .await
        .assert_invalid(&["file"]);
    app.post(format!("/dashboard/competencies/import?organization={}", other.id))
        .acting_as(&fixture.owner)
        .attach(
            "file",
            Attachment::from_data(b"ID number,Short name\nA,Alpha\n".to_vec(), "bad.csv"),
        )
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn framework_management_is_isolated_between_organizations(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let outsider = User::factory().create().await?;
    let other = Organization::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: other.id,
        user_id: outsider.id,
        role: OrganizationRole::Owner
    })
    .await?;
    let framework_url = format!("/dashboard/competencies/{}", fixture.framework.id);

    app.get(&framework_url).acting_as(&outsider).await.assert_not_found();
    app.get(format!("{framework_url}/export"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get(&framework_url)
        .acting_as(&fixture.learner)
        .await
        .assert_forbidden();
    app.get(&framework_url)
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .component("competencies/Framework")
        .equals("competencies.1.depth", 1);

    let foreign_scale = competencies::default_scale(other.id).await?;
    let foreign = create!(CompetencyFramework {
        organization_id: other.id,
        scale_id: foreign_scale.id,
        name: "Other",
        id_number: "OTH",
    })
    .await?;
    let foreign_competency = create!(Competency {
        framework_id: foreign.id,
        short_name: "X",
        id_number: "X"
    })
    .await?;
    app.post(link_url(&fixture))
        .acting_as(&fixture.teacher)
        .form([
            ("competency_id", foreign_competency.id.to_string()),
            ("rule_outcome", "complete".into()),
        ])
        .await
        .assert_invalid(&["competency_id"]);
    app.put(format!("{framework_url}/competencies/{}", fixture.child.id))
        .acting_as(&fixture.owner)
        .form([
            ("short_name", "Reading charts"),
            ("id_number", "DIG-1.1"),
            ("parent_id", &foreign_competency.id.to_string()),
        ])
        .await
        .assert_invalid(&["parent_id"]);
    app.put(format!("{framework_url}/competencies/{}", fixture.parent.id))
        .acting_as(&fixture.owner)
        .form([
            ("short_name", "Loop"),
            ("id_number", "DIG-1"),
            ("parent_id", &fixture.child.id.to_string()),
        ])
        .await
        .assert_invalid(&["parent_id"]);

    Ok(())
}

#[laravel::test]
async fn owners_build_frameworks_with_custom_scales(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let url = format!("/dashboard/competencies?organization={}", fixture.organization.id);
    app.post(&url)
        .acting_as(&fixture.owner)
        .form([
            ("name", "Leadership"),
            ("id_number", "LEAD"),
            ("scale", "Emerging, Developing"),
        ])
        .await
        .assert_invalid(&["scale"]);
    app.post(&url)
        .acting_as(&fixture.owner)
        .form([
            ("name", "Leadership"),
            ("id_number", "LEAD"),
            ("scale", "Emerging, Capable*, Leading*"),
        ])
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&fixture.owner)
        .form([("name", "Again"), ("id_number", "LEAD")])
        .await
        .assert_invalid(&["id_number"]);

    let framework = CompetencyFramework::query()
        .filter(CompetencyFramework::id_number.eq("LEAD"))
        .first_or_fail()
        .await?;
    let scale = app::models::ProficiencyScale::find_or_fail(framework.scale_id).await?;
    assert_eq!(scale.default_rating, 2);
    assert!(!scale.is_proficient(1) && scale.is_proficient(3));

    app.post(format!("/dashboard/competencies/{}/competencies", framework.id))
        .acting_as(&fixture.owner)
        .form([("short_name", "Delegation"), ("id_number", "LEAD-1")])
        .await
        .assert_redirect();
    app.assert_database_has(
        "competencies",
        json!({ "framework_id": framework.id, "id_number": "LEAD-1" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_competency_api_lists_frameworks(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (_, raw) = app::actions::developer::create_api_key(
        &fixture.owner,
        app::actions::developer::NewApiKey {
            organization_id: fixture.organization.id,
            name: "Competencies",
            scopes: &["competencies:read".to_owned()],
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await?;

    app.get("/api/v1/competency-frameworks")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.0.id_number", "DIG")
        .assert_json_path("data.0.scale.levels.1.proficient", true)
        .assert_json_path("data.0.competencies.1.parent_id", fixture.parent.id)
        .assert_json_count_at("data", 1);

    Ok(())
}
