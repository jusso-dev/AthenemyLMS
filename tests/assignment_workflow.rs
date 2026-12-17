use app::actions::assessments::teams;
use app::actions::developer::{NewApiKey, create_api_key};
use app::actions::enrollments;
use app::models::{
    Assessment, AssessmentAttempt, AssessmentFile, AssessmentOverride, AssessmentSubmission, Course, FileRole,
    LearningEvent, ModerationMethod, Organization, OrganizationMembership, OrganizationRole, SubmissionAnnotation,
    SubmissionMarker, SubmissionStatus, User, WorkflowState,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

struct Setup {
    teacher: User,
    learner: User,
    course: Course,
    assignment: Assessment,
}

/// A published course, an enrolled learner and a percentage-graded assignment using the workflow.
async fn setup() -> laravel::Result<Setup> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = Course::factory()
        .published()
        .for_(Course::instructor, &teacher)
        .create()
        .await?;
    enrollments::enroll(&learner, &course, "self").await?;
    let assignment = Assessment::factory()
        .assignment()
        .for_(Assessment::course, &course)
        .state(|assessment, _| assessment.marking_workflow(true).passing_score(50))
        .create()
        .await?;

    Ok(Setup {
        teacher,
        learner,
        course,
        assignment,
    })
}

fn learn(setup: &Setup) -> String {
    format!("/learn/{}/assessments/{}", setup.course.slug, setup.assignment.id)
}

fn manage(setup: &Setup, path: &str) -> String {
    format!("/dashboard/courses/{}{path}", setup.course.slug)
}

async fn hand_in(app: &Application, setup: &Setup, user: &User, text: &str) -> laravel::Result<AssessmentSubmission> {
    app.post(format!("{}/attempts", learn(setup)))
        .acting_as(user)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(setup.assignment.id) & AssessmentAttempt::user_id.eq(user.id))
        .filter(AssessmentAttempt::submitted_at.is_null())
        .first_or_fail()
        .await?;
    app.post(format!("{}/attempts/{}/submission", learn(setup), attempt.id))
        .acting_as(user)
        .attach("files[]", Attachment::from_data(minimal_pdf(), "essay.pdf"))
        .form([("response_text", text), ("statement_accepted", "1")])
        .await
        .assert_redirect();

    AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await
}

fn minimal_pdf() -> Vec<u8> {
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for object in [
        "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n",
        "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1/MediaBox[0 0 612 792]>>endobj\n",
        "3 0 obj<</Type/Page/Parent 2 0 R/Contents 4 0 R>>endobj\n",
        "4 0 obj<</Length 8>>stream\n0 0 m S\nendstream endobj\n",
    ] {
        offsets.push(pdf.len());
        pdf.extend_from_slice(object.as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    pdf
}

#[laravel::test]
async fn marks_stay_hidden_until_released_and_release_fires_events(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let setup = setup().await?;
    let submission = hand_in(&app, &setup, &setup.learner, "My essay").await?;
    assert_eq!(submission.workflow_state, WorkflowState::NotMarked);
    let files = AssessmentFile::query()
        .filter(AssessmentFile::submission_id.eq(submission.id))
        .get()
        .await?;
    assert_eq!(files.len(), 1);

    app.put(manage(&setup, &format!("/grading/{}", submission.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 82, "feedback": "Clear argument.", "workflow_state": "ready_for_release" }))
        .await
        .assert_redirect();

    let marked = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(marked.workflow_state, WorkflowState::ReadyForRelease);
    assert_eq!(marked.status, SubmissionStatus::Submitted);
    assert_eq!(marked.score, 82);

    let result = format!("{}/results/{}", learn(&setup), submission.id);
    let hidden = app.get(&result).acting_as(&setup.learner).await;
    hidden
        .assert_inertia()
        .equals("submission.summary.score", Value::Null)
        .equals("submission.feedback", Value::Null)
        .equals("submission.released", false);
    assert!(!hidden.text().contains("Clear argument."));
    app.get(format!("/dashboard/grades/{}", setup.course.slug))
        .acting_as(&setup.learner)
        .await
        .assert_inertia()
        .equals("items.0.score", Value::Null)
        .equals("items.0.awaiting_release", true);
    assert!(
        !LearningEvent::query()
            .filter(LearningEvent::kind.eq("submission.released"))
            .exists()
            .await?
    );

    app.post(manage(&setup, "/grading-actions"))
        .acting_as(&setup.teacher)
        .json(json!({ "action": "release", "submission_ids": [submission.id] }))
        .await
        .assert_redirect();

    let released = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(released.workflow_state, WorkflowState::Released);
    assert_eq!(released.status, SubmissionStatus::Graded);
    assert!(released.passed);
    app.get(&result)
        .acting_as(&setup.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", 82)
        .equals("submission.feedback", "Clear argument.");
    for kind in ["submission.released", "assessment.graded"] {
        assert!(
            LearningEvent::query()
                .filter(LearningEvent::kind.eq(kind))
                .exists()
                .await?,
            "missing {kind}"
        );
    }
    app.assert_database_has(
        "grade_history",
        json!({ "user_id": setup.learner.id, "action": "released", "new_score": 82 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn blind_marking_never_leaks_identity(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut setup = setup().await?;
    update!(setup.assignment { blind_marking: true }).await?;
    let submission = hand_in(&app, &setup, &setup.learner, "Anonymous essay").await?;

    for url in [
        manage(&setup, "/grading"),
        manage(&setup, &format!("/grading/{}", submission.id)),
    ] {
        let page = app.get(&url).acting_as(&setup.teacher).await;
        page.assert_ok();
        let body = page.text();
        assert!(!body.contains(&setup.learner.name), "name leaked on {url}");
        assert!(!body.contains(&setup.learner.email), "email leaked on {url}");
        assert!(body.contains("Participant "), "no participant label on {url}");
    }
    app.get(manage(&setup, &format!("/grading/{}", submission.id)))
        .acting_as(&setup.teacher)
        .await
        .assert_inertia()
        .equals("learner.id", Value::Null)
        .equals("learner.blind", true);

    let organization = Organization::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: setup.teacher.id,
        role: OrganizationRole::Owner,
    })
    .await?;
    let mut course = setup.course.clone();
    update!(course {
        organization_id: organization.id
    })
    .await?;
    let (_, token) = create_api_key(
        &setup.teacher,
        NewApiKey {
            organization_id: organization.id,
            name: "Blind check",
            scopes: &["assessments:read".to_owned()],
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await?;
    let api = app
        .get(format!("/api/v1/assessments/{}/submissions", setup.assignment.id))
        .token(&token)
        .await;
    api.assert_ok().assert_json_path("data.0.workflow_state", "not_marked");
    assert!(!api.text().contains(&setup.learner.email));
    assert!(!api.text().contains(&setup.learner.name));

    // Revealing is irreversible and limited to course leads; then names show.
    app.post(manage(
        &setup,
        &format!("/assessments/{}/identity-reveal", setup.assignment.id),
    ))
    .acting_as(&setup.teacher)
    .await
    .assert_redirect();
    let page = app.get(manage(&setup, "/grading")).acting_as(&setup.teacher).await;
    assert!(page.text().contains(&setup.learner.name));

    Ok(())
}

#[laravel::test]
async fn multiple_markers_average_into_the_agreed_mark(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut setup = setup().await?;
    update!(setup.assignment { moderation_method: ModerationMethod::Average }).await?;
    let second = User::factory().admin().create().await?;
    let submission = hand_in(&app, &setup, &setup.learner, "Essay").await?;

    for marker in [&setup.teacher, &second] {
        app.post(manage(&setup, "/grading-actions"))
            .acting_as(&setup.teacher)
            .json(json!({ "action": "allocate", "submission_ids": [submission.id], "marker_id": marker.id }))
            .await
            .assert_redirect();
    }
    assert_eq!(
        SubmissionMarker::query()
            .filter(SubmissionMarker::submission_id.eq(submission.id))
            .count()
            .await?,
        2
    );

    let mark_url = manage(&setup, &format!("/grading/{}/mark", submission.id));
    app.put(&mark_url)
        .acting_as(&setup.teacher)
        .json(json!({ "score": 70 }))
        .await
        .assert_redirect();
    let midway = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(midway.workflow_state, WorkflowState::InMarking);
    assert!(midway.graded_at.is_none());

    app.put(&mark_url)
        .acting_as(&second)
        .json(json!({ "score": 91 }))
        .await
        .assert_redirect();
    let agreed = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(agreed.score, 81);
    assert_eq!(agreed.workflow_state, WorkflowState::ReadyForRelease);
    assert_eq!(agreed.status, SubmissionStatus::Submitted);

    let outsider = User::factory().instructor().create().await?;
    app.put(&mark_url)
        .acting_as(&outsider)
        .json(json!({ "score": 10 }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn team_submissions_share_the_grade_unless_overridden(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut setup = setup().await?;
    update!(setup.assignment { team_submission: true, marking_workflow: false }).await?;
    let teammate = User::factory().create().await?;
    enrollments::enroll(&teammate, &setup.course, "self").await?;
    teams::create_team(
        setup.assignment.id,
        setup.course.id,
        "Team Gold",
        &[setup.learner.id, teammate.id],
        None,
    )
    .await?;

    let lead = hand_in(&app, &setup, &setup.learner, "Our report").await?;
    let copy = AssessmentSubmission::query()
        .filter(
            AssessmentSubmission::assessment_id.eq(setup.assignment.id) & AssessmentSubmission::user_id.eq(teammate.id),
        )
        .first_or_fail()
        .await?;
    assert_eq!(copy.team_submission_id, Some(lead.id));
    assert_eq!(copy.response_text.as_deref(), Some("Our report"));

    app.post(format!("{}/attempts", learn(&setup)))
        .acting_as(&teammate)
        .await
        .assert_redirect();
    assert!(
        !AssessmentAttempt::query()
            .filter(AssessmentAttempt::user_id.eq(teammate.id))
            .exists()
            .await?,
        "teammates can't hand in again once the team has"
    );

    app.put(manage(&setup, &format!("/grading/{}", lead.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 75 }))
        .await
        .assert_redirect();
    assert_eq!(AssessmentSubmission::find_or_fail(copy.id).await?.score, 75);

    app.put(manage(&setup, &format!("/grading/{}", copy.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 90 }))
        .await
        .assert_redirect();
    app.put(manage(&setup, &format!("/grading/{}", lead.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 60 }))
        .await
        .assert_redirect();
    let individual = AssessmentSubmission::find_or_fail(copy.id).await?;
    assert!(individual.team_override);
    assert_eq!(individual.score, 90);

    Ok(())
}

#[laravel::test]
async fn late_penalties_overrides_and_submission_rules(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut setup = setup().await?;
    app.freeze_second();
    let due = laravel::now().timestamp() - 30.hours();
    update!(setup.assignment {
        marking_workflow: false,
        due_at: due,
        late_penalty_per_day: 10,
        late_penalty_max: 50,
        submission_statement: "This is my own work.",
        word_limit: 3,
        accepted_file_types: json!(["pdf"]),
    })
    .await?;

    app.post(format!("{}/attempts", learn(&setup)))
        .acting_as(&setup.learner)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::user_id.eq(setup.learner.id))
        .first_or_fail()
        .await?;
    let submit = format!("{}/attempts/{}/submission", learn(&setup), attempt.id);
    app.post(&submit)
        .acting_as(&setup.learner)
        .form([("response_text", "short")])
        .await
        .assert_invalid(&["statement_accepted"]);
    app.post(&submit)
        .acting_as(&setup.learner)
        .form([
            ("response_text", "far too many words here"),
            ("statement_accepted", "1"),
        ])
        .await
        .assert_invalid(&["response_text"]);
    app.post(&submit)
        .acting_as(&setup.learner)
        .attach(
            "files[]",
            Attachment::from_data(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(), "diagram.png"),
        )
        .form([("response_text", "ok"), ("statement_accepted", "1")])
        .await
        .assert_invalid(&["files"]);
    app.post(&submit)
        .acting_as(&setup.learner)
        .form([("response_text", "two words"), ("statement_accepted", "1")])
        .await
        .assert_redirect();

    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(submission.late_penalty, 20, "30 hours late is two days at 10 points");
    app.put(manage(&setup, &format!("/grading/{}", submission.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 80 }))
        .await
        .assert_redirect();
    let graded = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!((graded.raw_score, graded.score), (Some(80), 60));

    // A learner's extension moves their due date, so the same lateness isn't penalised.
    let other = User::factory().create().await?;
    enrollments::enroll(&other, &setup.course, "self").await?;
    app.post(manage(
        &setup,
        &format!("/assessments/{}/overrides", setup.assignment.id),
    ))
    .acting_as(&setup.teacher)
    .json(json!({ "user_id": other.id, "due_at": (laravel::now().timestamp() + 24.hours()).to_string() }))
    .await
    .assert_redirect();
    assert!(
        AssessmentOverride::query()
            .filter(AssessmentOverride::user_id.eq(other.id))
            .exists()
            .await?
    );
    app.post(format!("{}/attempts", learn(&setup)))
        .acting_as(&other)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::user_id.eq(other.id))
        .first_or_fail()
        .await?;
    app.post(format!("{}/attempts/{}/submission", learn(&setup), attempt.id))
        .acting_as(&other)
        .form([("response_text", "on time"), ("statement_accepted", "1")])
        .await
        .assert_redirect();
    let on_time = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(on_time.late_penalty, 0);

    Ok(())
}

#[laravel::test]
async fn reopen_rules_control_resubmission(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut setup = setup().await?;
    update!(setup.assignment {
        marking_workflow: false,
        reopen_method: app::models::ReopenMethod::Manual,
    })
    .await?;
    let first = hand_in(&app, &setup, &setup.learner, "v1").await?;

    app.post(format!("{}/attempts", learn(&setup)))
        .acting_as(&setup.learner)
        .await
        .assert_redirect();
    assert_eq!(
        AssessmentAttempt::query()
            .filter(AssessmentAttempt::user_id.eq(setup.learner.id))
            .count()
            .await?,
        1
    );

    app.post(manage(&setup, "/grading-actions"))
        .acting_as(&setup.teacher)
        .json(json!({ "action": "reopen", "submission_ids": [first.id] }))
        .await
        .assert_redirect();
    let second = hand_in(&app, &setup, &setup.learner, "v2").await?;
    assert_eq!(second.attempt_number, 2);

    Ok(())
}

#[laravel::test]
async fn annotations_are_released_with_the_mark(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let setup = setup().await?;
    let submission = hand_in(&app, &setup, &setup.learner, "See PDF").await?;
    let file = AssessmentFile::query()
        .filter(AssessmentFile::submission_id.eq(submission.id) & AssessmentFile::role.eq(FileRole::Submission))
        .first_or_fail()
        .await?;

    app.put(manage(&setup, &format!("/assessment-files/{}/annotations", file.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "page": 1, "items": [
            { "id": "a", "type": "comment", "x": 0.2, "y": 0.2, "text": "Great intro" },
            { "id": "b", "type": "highlight", "x": 0.1, "y": 0.3, "w": 0.5, "h": 0.04 },
            { "id": "c", "type": "evil", "x": 9 },
        ] }))
        .await
        .assert_ok();
    let stored = SubmissionAnnotation::query()
        .filter(SubmissionAnnotation::file_id.eq(file.id))
        .first_or_fail()
        .await?;
    assert_eq!(stored.items.as_array().map(Vec::len), Some(2));

    app.put(manage(&setup, &format!("/assessment-files/{}/annotations", file.id)))
        .acting_as(&setup.learner)
        .json(json!({ "page": 1, "items": [] }))
        .await
        .assert_not_found();

    let annotated = format!("/learn/{}/assessment-files/{}/annotated", setup.course.slug, file.id);
    app.get(&annotated).acting_as(&setup.learner).await.assert_not_found();
    app.get(manage(&setup, &format!("/assessment-files/{}/annotated", file.id)))
        .acting_as(&setup.teacher)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf");

    app.put(manage(&setup, &format!("/grading/{}", submission.id)))
        .acting_as(&setup.teacher)
        .json(json!({ "score": 70, "workflow_state": "released" }))
        .await
        .assert_redirect();

    let pdf = app.get(&annotated).acting_as(&setup.learner).await;
    pdf.assert_ok();
    let result = app
        .get(format!("{}/results/{}", learn(&setup), submission.id))
        .acting_as(&setup.learner)
        .await;
    result.assert_inertia().equals("files.0.annotated", true);
    assert!(result.text().contains("Great intro"));

    let classmate = User::factory().create().await?;
    enrollments::enroll(&classmate, &setup.course, "self").await?;
    app.get(&annotated).acting_as(&classmate).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn concurrent_annotation_saves_upsert_without_conflict(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let setup = setup().await?;
    let submission = hand_in(&app, &setup, &setup.learner, "See PDF").await?;
    let file = AssessmentFile::query()
        .filter(AssessmentFile::submission_id.eq(submission.id) & AssessmentFile::role.eq(FileRole::Submission))
        .first_or_fail()
        .await?;
    let url = manage(&setup, &format!("/assessment-files/{}/annotations", file.id));

    let (first, second) = tokio::join!(
        app.put(&url).acting_as(&setup.teacher).json(json!({
            "page": 1,
            "items": [{ "id": "a", "type": "comment", "x": 0.2, "y": 0.2, "text": "" }],
        })),
        app.put(&url).acting_as(&setup.teacher).json(json!({
            "page": 1,
            "items": [{ "id": "a", "type": "comment", "x": 0.2, "y": 0.2, "text": "Strong opening." }],
        })),
    );
    first.assert_ok();
    second.assert_ok();

    app.put(&url)
        .acting_as(&setup.teacher)
        .json(json!({
            "page": 1,
            "items": [{ "id": "a", "type": "comment", "x": 0.2, "y": 0.2, "text": "Final note." }],
        }))
        .await
        .assert_ok();

    let rows = SubmissionAnnotation::query()
        .filter(SubmissionAnnotation::file_id.eq(file.id) & SubmissionAnnotation::page.eq(1))
        .get()
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].items[0]["text"], "Final note.");

    Ok(())
}

#[laravel::test]
async fn workflow_filters_and_api_expose_state(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let setup = setup().await?;
    let submission = hand_in(&app, &setup, &setup.learner, "Essay").await?;
    create!(SubmissionMarker {
        submission_id: submission.id,
        marker_id: setup.teacher.id,
    })
    .await?;

    app.get(manage(&setup, "/grading?state=not_marked&mine=1"))
        .acting_as(&setup.teacher)
        .await
        .assert_inertia()
        .has_count("submissions.data", 1);
    app.get(manage(&setup, "/grading?state=released"))
        .acting_as(&setup.teacher)
        .await
        .assert_inertia()
        .has_count("submissions.data", 0);

    app.post(manage(&setup, "/grading-actions"))
        .acting_as(&setup.teacher)
        .json(json!({ "action": "set_state", "submission_ids": [submission.id], "state": "in_review" }))
        .await
        .assert_redirect();
    assert_eq!(
        AssessmentSubmission::find_or_fail(submission.id).await?.workflow_state,
        WorkflowState::InReview
    );

    Ok(())
}

#[laravel::test]
async fn course_groups_become_assignment_teams_once(app: Application) -> laravel::Result<()> {
    use app::models::{AssessmentTeam, CourseGroup, CourseGroupMember};

    let setup = setup().await?;
    let teammate = User::factory().create().await?;
    enrollments::enroll(&teammate, &setup.course, "self").await?;
    let group = create!(CourseGroup {
        course_id: setup.course.id,
        name: "Red team"
    })
    .await?;
    for user in [&setup.learner, &teammate] {
        create!(CourseGroupMember {
            course_group_id: group.id,
            user_id: user.id
        })
        .await?;
    }

    let teams_url = manage(&setup, &format!("/assessments/{}/teams", setup.assignment.id));
    for _ in 0..2 {
        app.post(&teams_url)
            .acting_as(&setup.teacher)
            .json(json!({ "from_groups": true }))
            .await
            .assert_redirect();
    }

    let created = AssessmentTeam::query()
        .filter(AssessmentTeam::assessment_id.eq(setup.assignment.id))
        .get()
        .await?;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].course_group_id, Some(group.id));
    let team = teams::team_for(setup.assignment.id, teammate.id)
        .await?
        .expect("on a team");
    assert_eq!(team.member_ids.len(), 2);

    Ok(())
}
