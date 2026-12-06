#[path = "support/collaboration.rs"]
mod support;

use app::actions::collaboration::feedback;
use app::models::{CollaborativeActivity, FeedbackQuestion, FeedbackResponse, User};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn survey(
    fixture: &Fixture,
    settings: serde_json::Value,
) -> laravel::Result<(CollaborativeActivity, Vec<FeedbackQuestion>)> {
    let survey = activity(fixture, "feedback", settings).await?;
    let questions = vec![
        feedback::add_question(&survey, "rating", "Useful?", vec!["5".into()], true).await?,
        feedback::add_question(
            &survey,
            "multiple_choice",
            "Time",
            vec!["Short".into(), "Long".into()],
            false,
        )
        .await?,
        feedback::add_question(&survey, "long_text", "Comments", vec![], false).await?,
    ];
    Ok((survey, questions))
}

async fn respond(
    app: &Application,
    url: &str,
    user: &User,
    answers: serde_json::Value,
) -> laravel::testing::TestResponse {
    app.post(format!("{url}/responses"))
        .acting_as(user)
        .form([("answers", answers.to_string())])
        .await
}

#[laravel::test]
async fn submitting_completes_and_anonymous_responses_store_no_identity(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (survey, q) = survey(&fixture, json!({ "anonymous": true })).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &survey);

    respond(&app, &url, &learner, json!({ q[1].id.to_string(): "Short" }))
        .await
        .assert_invalid(&["answers"]);
    respond(&app, &url, &learner, json!({ q[0].id.to_string(): "9" }))
        .await
        .assert_invalid(&["answers"]);
    respond(
        &app,
        &url,
        &learner,
        json!({ q[0].id.to_string(): "4", q[1].id.to_string(): "Short", q[2].id.to_string(): "More examples" }),
    )
    .await
    .assert_redirect();

    let response = FeedbackResponse::query().first_or_fail().await?;
    assert_eq!(response.user_id, None);
    assert!(completed(&fixture.course, &survey, &learner).await?);
    let event = app::models::LearningEvent::query()
        .filter(app::models::LearningEvent::kind.eq("feedback.submitted"))
        .first_or_fail()
        .await?;
    assert_eq!(
        event.user_id, None,
        "anonymous submissions don't name the learner in events either"
    );

    respond(&app, &url, &learner, json!({ q[0].id.to_string(): "5" }))
        .await
        .assert_invalid(&["answers"]);
    assert_eq!(
        FeedbackResponse::query().count().await?,
        1,
        "one response unless multiple submissions are on"
    );

    let csv = app
        .get(format!("{}/feedback-export", setup_url(&fixture, &survey)))
        .acting_as(&fixture.teacher)
        .await;
    let csv = csv.assert_ok().text();
    assert!(!csv.contains("Respondent"));
    assert!(!csv.contains(&learner.name));
    assert!(csv.contains("More examples"));

    let teacher_view = app.get(&url).acting_as(&fixture.teacher).await;
    assert!(!teacher_view.assert_ok().text().contains(&learner.name));

    Ok(())
}

#[laravel::test]
async fn results_are_analysed_and_exported_for_staff_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (survey, q) = survey(&fixture, json!({ "anonymous": false, "multiple_submissions": true })).await?;
    let (a, b) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let url = url(&fixture, &survey);
    respond(
        &app,
        &url,
        &a,
        json!({ q[0].id.to_string(): "5", q[1].id.to_string(): "Long" }),
    )
    .await
    .assert_redirect();
    respond(&app, &url, &a, json!({ q[0].id.to_string(): "4" }))
        .await
        .assert_redirect();
    respond(&app, &url, &b, json!({ q[0].id.to_string(): "3" }))
        .await
        .assert_redirect();

    app.get(&url)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .equals("results.count", 3)
        .equals("results.questions.0.average", 4.0)
        .equals("results.questions.1.bars.1.count", 1);
    app.get(&url)
        .acting_as(&b)
        .await
        .assert_inertia()
        .equals("results", serde_json::Value::Null);

    let export = format!("{}/feedback-export", setup_url(&fixture, &survey));
    app.get(&export).acting_as(&a).await.assert_not_found();
    let csv = app.get(&export).acting_as(&fixture.teacher).await;
    assert!(
        csv.assert_ok().text().contains(&a.name),
        "named feedback includes the respondent"
    );
    app.get(format!("{export}?format=xlsx"))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "spreadsheetml");

    Ok(())
}

#[laravel::test]
async fn closed_or_hidden_feedback_refuses_responses(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (mut survey, q) = survey(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &survey);
    update!(survey {
        closes_at: Some(laravel::now().timestamp())
    })
    .await?;
    app.travel(1.minutes());
    respond(&app, &url, &learner, json!({ q[0].id.to_string(): "4" }))
        .await
        .assert_invalid(&["answers"]);

    restrict_hidden(&fixture.course, &survey).await?;
    respond(&app, &url, &learner, json!({ q[0].id.to_string(): "4" }))
        .await
        .assert_not_found();
    app.post(format!("{}/questions", setup_url(&fixture, &survey)))
        .acting_as(&learner)
        .form([("kind", "short_text"), ("label", "Sneaky")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn text_answers_and_info_blocks_are_escaped(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let survey = activity(&fixture, "feedback", json!({ "results_to_learners": true })).await?;
    feedback::add_question(&survey, "info", "<script>alert(1)</script>Read this", vec![], false).await?;
    let text = feedback::add_question(&survey, "short_text", "Name a tool", vec![], false).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &survey);
    respond(
        &app,
        &url,
        &learner,
        json!({ text.id.to_string(): "<img src=x onerror=alert(1)>" }),
    )
    .await
    .assert_redirect();

    let response = app.get(&url).acting_as(&learner).await;
    let page = response.assert_inertia();
    let info = page.prop("questions.0.html").cloned().unwrap_or_default();
    assert!(!info.as_str().unwrap_or_default().contains("<script"));
    assert_eq!(
        page.prop("results.questions.0.texts.0").and_then(|v| v.as_str()),
        Some("<img src=x onerror=alert(1)>"),
        "text answers are data, rendered as text by React"
    );

    Ok(())
}
