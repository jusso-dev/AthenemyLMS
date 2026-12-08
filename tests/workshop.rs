#[path = "support/collaboration.rs"]
mod support;

use app::actions::collaboration::workshop;
use app::models::{CollaborativeActivity, WorkshopAssessment, WorkshopCriterion, WorkshopSubmission};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn workshop_with_criteria(
    fixture: &Fixture,
    settings: serde_json::Value,
) -> laravel::Result<CollaborativeActivity> {
    let activity = activity(fixture, "workshop", settings).await?;
    create!(WorkshopCriterion {
        activity_id: activity.id,
        description: "Clear",
        max_score: 10,
        weight: 1,
        levels: json!([]),
        position: 0,
    })
    .await?;
    Ok(activity)
}

async fn phase(app: &Application, fixture: &Fixture, activity: &CollaborativeActivity, phase: &str) {
    app.put(format!("{}/phase", setup_url(fixture, activity)))
        .acting_as(&fixture.teacher)
        .form([("phase", phase)])
        .await
        .assert_redirect();
}

async fn submit(
    app: &Application,
    fixture: &Fixture,
    activity: &CollaborativeActivity,
    user: &app::models::User,
    body: &str,
) {
    app.post(format!("{}/submission", url(fixture, activity)))
        .acting_as(user)
        .form([("title", "My outcomes"), ("body", body)])
        .await
        .assert_redirect();
}

#[laravel::test]
async fn a_full_peer_assessment_cycle_grades_submissions_and_assessors(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({ "reviewers": 2 })).await?;
    let learners = [
        learner(&fixture.course).await?,
        learner(&fixture.course).await?,
        learner(&fixture.course).await?,
    ];

    submit(&app, &fixture, &activity, &learners[0], "Too early").await;
    assert_eq!(
        WorkshopSubmission::query().count().await?,
        0,
        "submissions wait for the submission phase"
    );

    phase(&app, &fixture, &activity, "submission").await;
    for (index, learner) in learners.iter().enumerate() {
        submit(&app, &fixture, &activity, learner, &format!("Outcome set {index}")).await;
    }
    assert_eq!(WorkshopSubmission::query().count().await?, 3);

    phase(&app, &fixture, &activity, "assessment").await;
    app.post(format!("{}/allocations", setup_url(&fixture, &activity)))
        .acting_as(&fixture.teacher)
        .form([("method", "random")])
        .await
        .assert_redirect();
    let allocations = WorkshopAssessment::query().get().await?;
    assert_eq!(allocations.len(), 6, "two reviewers for each of three submissions");
    for learner in &learners {
        assert_eq!(
            allocations.iter().filter(|a| a.reviewer_id == learner.id).count(),
            2,
            "load is balanced"
        );
    }
    let submissions = WorkshopSubmission::query().get().await?;
    for allocation in &allocations {
        let submission = submissions.iter().find(|s| s.id == allocation.submission_id).unwrap();
        assert_ne!(
            submission.author_id, allocation.reviewer_id,
            "no self-assessment unless enabled"
        );
    }

    let criterion = WorkshopCriterion::query().first_or_fail().await?;
    for allocation in &allocations {
        let author = submissions
            .iter()
            .find(|s| s.id == allocation.submission_id)
            .unwrap()
            .author_id;
        let score = if author == learners[0].id { 8.0 } else { 6.0 };
        let reviewer = learners.iter().find(|l| l.id == allocation.reviewer_id).unwrap();
        app.put(format!("{}/assessments/{}", url(&fixture, &activity), allocation.id))
            .acting_as(reviewer)
            .form([
                (
                    "scores",
                    json!({ criterion.id.to_string(): { "score": score, "comment": "Solid" } }).to_string(),
                ),
                ("feedback", "Nice work".to_owned()),
            ])
            .await
            .assert_redirect();
    }

    phase(&app, &fixture, &activity, "evaluation").await;
    let activity = reload(&activity).await?;
    assert_eq!(grade(activity.assessment_id, &learners[0]).await?, Some(80));
    assert_eq!(grade(activity.assessment_id, &learners[1]).await?, Some(60));
    assert_eq!(
        grade(activity.secondary_assessment_id, &learners[0]).await?,
        Some(100),
        "reviewers agreed"
    );
    assert!(events("workshop.phase_changed").await? >= 3);
    assert!(completed(&fixture.course, &activity, &learners[0]).await?);

    app.post(format!("{}/overrides", setup_url(&fixture, &activity)))
        .acting_as(&fixture.teacher)
        .form([
            ("submission_id", submissions[1].id.to_string()),
            ("grade", "95".to_owned()),
        ])
        .await
        .assert_redirect();
    let overridden = submissions[1].author_id;
    let author = learners.iter().find(|l| l.id == overridden).unwrap();
    assert_eq!(grade(activity.assessment_id, author).await?, Some(95));

    Ok(())
}

#[laravel::test]
async fn reviewers_only_open_their_own_allocations_and_names_stay_hidden(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({ "phase": "assessment" })).await?;
    let author = learner(&fixture.course).await?;
    let reviewer = learner(&fixture.course).await?;
    let outsider = learner(&fixture.course).await?;
    let submission = workshop::save_submission(&activity, &author, "Work", "Body", false).await?;
    workshop::create_allocation(submission.id, reviewer.id).await?;
    let allocation = WorkshopAssessment::query().first_or_fail().await?;
    let assess_url = format!("{}/assessments/{}", url(&fixture, &activity), allocation.id);

    app.get(&assess_url).acting_as(&outsider).await.assert_not_found();
    let response = app.get(&assess_url).acting_as(&reviewer).await;
    let page = response.assert_ok();
    assert!(
        !page.text().contains(&author.name),
        "authors are anonymous to reviewers by default"
    );
    app.get(url(&fixture, &activity))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("to_review.0.author", "Submission 1");

    Ok(())
}

#[laravel::test]
async fn learners_cannot_manage_workshops_and_strangers_get_404(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let stranger = app::models::User::factory().create().await?;

    app.put(format!("{}/phase", setup_url(&fixture, &activity)))
        .acting_as(&learner)
        .form([("phase", "closed")])
        .await
        .assert_not_found();
    app.get(setup_url(&fixture, &activity))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.get(url(&fixture, &activity))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(url(&fixture, &activity)).await.assert_redirect();
    assert_eq!(workshop::settings(&reload(&activity).await?).phase, "setup");

    Ok(())
}

#[laravel::test]
async fn hidden_workshops_404_by_direct_url(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({ "phase": "submission" })).await?;
    let learner = learner(&fixture.course).await?;
    restrict_hidden(&fixture.course, &activity).await?;

    app.get(url(&fixture, &activity))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.post(format!("{}/submission", url(&fixture, &activity)))
        .acting_as(&learner)
        .form([("title", "Sneaky"), ("body", "y")])
        .await
        .assert_not_found();
    app.get(url(&fixture, &activity))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn allocation_can_exclude_the_authors_group(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({ "reviewers": 3, "exclude_same_group": true })).await?;
    let (a, b, c) = (
        learner(&fixture.course).await?,
        learner(&fixture.course).await?,
        learner(&fixture.course).await?,
    );
    group(&fixture.course, "Red", &[&a, &b]).await?;
    group(&fixture.course, "Blue", &[&c]).await?;
    for user in [&a, &b, &c] {
        workshop::save_submission(&activity, user, "Work", "Body", false).await?;
    }

    workshop::allocate_random(&fixture.course, &activity, false).await?;
    let submission_a = WorkshopSubmission::query()
        .filter(WorkshopSubmission::author_id.eq(a.id))
        .first_or_fail()
        .await?;
    let reviewers: Vec<i64> = WorkshopAssessment::query()
        .filter(WorkshopAssessment::submission_id.eq(submission_a.id))
        .pluck(WorkshopAssessment::reviewer_id)
        .await?;
    assert_eq!(reviewers, vec![c.id], "only the other group reviews Red's work");

    Ok(())
}

#[laravel::test]
async fn submission_html_is_sanitised(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = workshop_with_criteria(&fixture, json!({ "phase": "submission" })).await?;
    let learner = learner(&fixture.course).await?;
    submit(
        &app,
        &fixture,
        &activity,
        &learner,
        "<script>alert(1)</script><img src=x onerror=alert(2)> ok",
    )
    .await;

    let response = app.get(url(&fixture, &activity)).acting_as(&learner).await;
    let html = response
        .assert_ok()
        .assert_inertia()
        .prop("submission.html")
        .cloned()
        .unwrap_or_default();
    let html = html.as_str().unwrap_or_default();
    assert!(!html.contains("<script"));
    assert!(!html.contains("onerror"));

    Ok(())
}

#[laravel::test]
async fn rubric_scores_must_be_one_of_the_levels(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = activity(
        &fixture,
        "workshop",
        json!({ "phase": "assessment", "strategy": "rubric" }),
    )
    .await?;
    let criterion = create!(WorkshopCriterion {
        activity_id: activity.id,
        description: "Depth",
        max_score: 10,
        weight: 1,
        levels: json!([{ "score": 0, "definition": "None" }, { "score": 4, "definition": "Great" }]),
        position: 0,
    })
    .await?;
    let (author, reviewer) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let submission = workshop::save_submission(&activity, &author, "Work", "Body", false).await?;
    workshop::create_allocation(submission.id, reviewer.id).await?;
    let allocation = WorkshopAssessment::query().first_or_fail().await?;
    let assess = format!("{}/assessments/{}", url(&fixture, &activity), allocation.id);

    app.put(&assess)
        .acting_as(&reviewer)
        .form([(
            "scores",
            json!({ criterion.id.to_string(): { "score": 3 } }).to_string(),
        )])
        .await
        .assert_invalid(&["scores"]);
    app.put(&assess)
        .acting_as(&reviewer)
        .form([(
            "scores",
            json!({ criterion.id.to_string(): { "score": 4 } }).to_string(),
        )])
        .await
        .assert_redirect();
    assert_eq!(
        WorkshopAssessment::find_or_fail(allocation.id).await?.grade,
        Some(100.0)
    );
    Ok(())
}
