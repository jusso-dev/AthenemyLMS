#[path = "support/collaboration.rs"]
mod support;

use std::io::Write;

use app::models::{CollaborativeActivity, H5pAttempt, User};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::*;

const SAMPLE: &str = "database/fixtures/h5p/quick-check.h5p";

async fn uploaded(app: &Application, fixture: &Fixture) -> laravel::Result<CollaborativeActivity> {
    let activity = activity(fixture, "h5p", json!({})).await?;
    app.post(format!("{}/package", setup_url(fixture, &activity)))
        .acting_as(&fixture.teacher)
        .attach("package", Attachment::from_path(SAMPLE))
        .await
        .assert_redirect();
    reload(&activity).await
}

async fn launch(app: &Application, fixture: &Fixture, activity: &CollaborativeActivity, user: &User) -> Value {
    app.post(format!("{}/sessions", url(fixture, activity)))
        .acting_as(user)
        .json(json!({}))
        .await
        .assert_ok()
        .json()
}

fn scored(raw: f64, max: f64, verb: &str) -> Value {
    json!({
        "verb": { "id": format!("http://adlnet.gov/expapi/verbs/{verb}") },
        "result": { "score": { "raw": raw, "max": max }, "completion": true, "success": raw >= max },
        "context": { "contextActivities": {} },
    })
}

#[laravel::test]
async fn uploads_are_validated(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = activity(&fixture, "h5p", json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let dir = tempfile::tempdir()?;
    let bad = dir.path().join("bad.h5p");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&bad)?);
    zip.start_file("content/content.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"{}")?;
    zip.finish().unwrap();

    let setup = setup_url(&fixture, &activity);
    app.post(format!("{setup}/package"))
        .acting_as(&learner)
        .attach("package", Attachment::from_path(SAMPLE))
        .await
        .assert_not_found();
    app.post(format!("{setup}/package"))
        .acting_as(&fixture.teacher)
        .attach("package", Attachment::from_path(&bad))
        .await
        .assert_invalid(&["package"]);
    assert!(!app::actions::collaboration::h5p::is_ready(&reload(&activity).await?));

    let activity = uploaded(&app, &fixture).await?;
    let settings: app::actions::collaboration::h5p::Settings = activity.config();
    assert_eq!(settings.main_library.as_deref(), Some("H5P.AthenemyCheck"));

    Ok(())
}

#[laravel::test]
async fn the_player_is_sandboxed_and_token_scoped(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = uploaded(&app, &fixture).await?;
    let learner = learner(&fixture.course).await?;
    let stranger = User::factory().create().await?;
    let session = launch(&app, &fixture, &activity, &learner).await;
    let token = session["token"].as_str().unwrap();

    app.post(format!("{}/sessions", url(&fixture, &activity)))
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(format!("/h5p/play/{token}/index.html"))
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "sandbox allow-scripts")
        .assert_see("H5PStandalone");
    app.get(format!("/h5p/play/{token}/package/h5p.json")).await.assert_ok();
    app.get(format!("/h5p/play/{token}/package/../../.env"))
        .await
        .assert_not_found();
    app.get(format!("/h5p/play/{}/package/h5p.json", "a".repeat(64)))
        .await
        .assert_not_found();
    app.get("/h5p/player/main.bundle.js")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "javascript");
    app.get("/h5p/player/../../.env").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn xapi_statements_record_the_best_score_and_completion(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = uploaded(&app, &fixture).await?;
    let learner = learner(&fixture.course).await?;
    let session = launch(&app, &fixture, &activity, &learner).await;
    let token = session["token"].as_str().unwrap().to_owned();
    let statements = format!("{}/statements", url(&fixture, &activity));

    app.post(&statements)
        .acting_as(&learner)
        .json(json!({ "token": token, "statement": scored(1.0, 4.0, "answered") }))
        .await
        .assert_ok();
    app.post(&statements)
        .acting_as(&learner)
        .json(json!({ "token": token, "statement": scored(3.0, 4.0, "completed") }))
        .await
        .assert_ok();
    app.post(&statements)
        .acting_as(&learner)
        .json(json!({ "token": token, "statement": scored(2.0, 4.0, "completed") }))
        .await
        .assert_ok();
    let forged = app
        .post(&statements)
        .acting_as(&learner)
        .json(json!({ "token": token, "statement": scored(9.0, 4.0, "completed") }))
        .await;
    assert_eq!(forged.assert_ok().json()["recorded"], false);

    let attempt = H5pAttempt::query().first_or_fail().await?;
    assert!(attempt.completed);
    assert_eq!(attempt.scaled, Some(0.75));
    assert_eq!(grade(activity.assessment_id, &learner).await?, Some(75));
    assert!(completed(&fixture.course, &activity, &learner).await?);
    assert_eq!(events("h5p.completed").await?, 1);

    Ok(())
}

#[laravel::test]
async fn learners_cannot_post_scores_with_someone_elses_session(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = uploaded(&app, &fixture).await?;
    let (alice, mallory) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let session = launch(&app, &fixture, &activity, &alice).await;
    let token = session["token"].as_str().unwrap();

    app.post(format!("{}/statements", url(&fixture, &activity)))
        .acting_as(&mallory)
        .json(json!({ "token": token, "statement": scored(4.0, 4.0, "completed") }))
        .await
        .assert_forbidden();
    assert_eq!(H5pAttempt::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn hidden_h5p_activities_404_by_direct_url(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let activity = uploaded(&app, &fixture).await?;
    let learner = learner(&fixture.course).await?;
    restrict_hidden(&fixture.course, &activity).await?;
    app.get(url(&fixture, &activity))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.post(format!("{}/sessions", url(&fixture, &activity)))
        .acting_as(&learner)
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}
