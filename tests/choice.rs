#[path = "support/collaboration.rs"]
mod support;

use app::models::{ChoiceAnswer, ChoiceOption, CollaborativeActivity, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn options(activity: &CollaborativeActivity, limits: &[Option<i32>]) -> laravel::Result<Vec<ChoiceOption>> {
    let mut created = Vec::new();
    for (index, limit) in limits.iter().enumerate() {
        created.push(
            create!(ChoiceOption {
                activity_id: activity.id,
                text: format!("Option {}", index + 1),
                max_answers: *limit,
                position: index as i32,
            })
            .await?,
        );
    }
    Ok(created)
}

async fn answer(app: &Application, url: &str, user: &User, ids: &[i64]) -> laravel::testing::TestResponse {
    let fields: Vec<(&str, String)> = ids.iter().map(|id| ("options[]", id.to_string())).collect();
    app.post(format!("{url}/answers")).acting_as(user).form(fields).await
}

#[laravel::test]
async fn answering_completes_and_updates_replace_the_answer(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let poll = activity(&fixture, "choice", json!({ "allow_update": true })).await?;
    let opts = options(&poll, &[None, None]).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &poll);

    answer(&app, &url, &learner, &[opts[0].id, opts[1].id])
        .await
        .assert_invalid(&["options"]);
    answer(&app, &url, &learner, &[opts[0].id]).await.assert_redirect();
    assert!(completed(&fixture.course, &poll, &learner).await?);
    answer(&app, &url, &learner, &[opts[1].id]).await.assert_redirect();
    let answers = ChoiceAnswer::query().pluck(ChoiceAnswer::option_id).await?;
    assert_eq!(answers, vec![opts[1].id]);
    assert_eq!(events("choice.answered").await?, 2);

    Ok(())
}

#[laravel::test]
async fn limits_close_dates_and_locked_answers_are_enforced(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let poll = activity(
        &fixture,
        "choice",
        json!({ "limit_answers": true, "allow_update": false }),
    )
    .await?;
    let opts = options(&poll, &[Some(1), None]).await?;
    let (first, second) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let url = url(&fixture, &poll);

    answer(&app, &url, &first, &[opts[0].id]).await.assert_redirect();
    answer(&app, &url, &second, &[opts[0].id])
        .await
        .assert_invalid(&["options"]);
    answer(&app, &url, &first, &[opts[1].id])
        .await
        .assert_invalid(&["options"]);

    let other = activity(&fixture, "choice", json!({})).await?;
    let other_opts = options(&other, &[None]).await?;
    let mut closed = other.clone();
    update!(closed {
        closes_at: Some(laravel::now().timestamp())
    })
    .await?;
    app.travel(1.minutes());
    answer(&app, &support::url(&fixture, &other), &second, &[other_opts[0].id])
        .await
        .assert_invalid(&["options"]);

    let foreign = options(&poll, &[None]).await?;
    answer(&app, &support::url(&fixture, &other), &second, &[foreign[0].id])
        .await
        .assert_invalid(&["options"]);

    Ok(())
}

#[laravel::test]
async fn results_follow_the_policy_and_anonymous_choices_never_show_names(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let poll = activity(
        &fixture,
        "choice",
        json!({ "show_results": "after_answer", "anonymous": true }),
    )
    .await?;
    let opts = options(&poll, &[None, None]).await?;
    let (voter, watcher) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let url = url(&fixture, &poll);
    answer(&app, &url, &voter, &[opts[0].id]).await.assert_redirect();

    app.get(&url)
        .acting_as(&watcher)
        .await
        .assert_inertia()
        .equals("results", serde_json::Value::Null);
    app.get(&url)
        .acting_as(&voter)
        .await
        .assert_inertia()
        .equals("results.0.count", 1);
    let response = app.get(&url).acting_as(&fixture.teacher).await;
    assert!(
        !response.assert_ok().text().contains(&voter.name),
        "teachers don't see names on anonymous choices"
    );

    let mut named = poll.clone();
    update!(named {
        settings: json!({ "show_results": "always", "anonymous": false })
    })
    .await?;
    app.get(&url)
        .acting_as(&watcher)
        .await
        .assert_inertia()
        .equals("results.0.names.0", voter.name.as_str());

    Ok(())
}

#[laravel::test]
async fn separate_groups_only_count_their_own_group(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    separate_groups(&fixture.course).await?;
    let poll = activity(&fixture, "choice", json!({ "show_results": "always" })).await?;
    let opts = options(&poll, &[None]).await?;
    let (red, blue) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    group(&fixture.course, "Red", &[&red]).await?;
    group(&fixture.course, "Blue", &[&blue]).await?;
    let url = url(&fixture, &poll);
    answer(&app, &url, &red, &[opts[0].id]).await.assert_redirect();

    app.get(&url)
        .acting_as(&blue)
        .await
        .assert_inertia()
        .equals("results.0.count", 0);
    app.get(&url)
        .acting_as(&red)
        .await
        .assert_inertia()
        .equals("results.0.count", 1);

    Ok(())
}

#[laravel::test]
async fn hidden_choices_404_and_learners_cannot_edit_options(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let poll = activity(&fixture, "choice", json!({})).await?;
    let opts = options(&poll, &[None]).await?;
    let learner = learner(&fixture.course).await?;

    app.post(format!("{}/options", setup_url(&fixture, &poll)))
        .acting_as(&learner)
        .form([("text", "Mine")])
        .await
        .assert_not_found();
    restrict_hidden(&fixture.course, &poll).await?;
    answer(&app, &url(&fixture, &poll), &learner, &[opts[0].id])
        .await
        .assert_not_found();
    assert_eq!(ChoiceAnswer::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_api_lists_activities_and_counts_without_names(app: Application) -> laravel::Result<()> {
    use app::actions::developer::{NewApiKey, create_api_key};
    use app::models::{Organization, OrganizationMembership, OrganizationRole};

    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: owner.id,
        role: OrganizationRole::Owner
    })
    .await?;
    let fixture = fixture().await?;
    let mut course = fixture.course.clone();
    update!(course {
        organization_id: organization.id
    })
    .await?;
    let poll = activity(&fixture, "choice", json!({ "anonymous": false })).await?;
    let opts = options(&poll, &[None]).await?;
    let voter = learner(&fixture.course).await?;
    answer(&app, &url(&fixture, &poll), &voter, &[opts[0].id])
        .await
        .assert_redirect();

    let key = |scopes: Vec<String>| {
        let owner = owner.clone();
        let organization_id = organization.id;
        async move {
            create_api_key(
                &owner,
                NewApiKey {
                    organization_id,
                    name: "k",
                    scopes: &scopes,
                    expires_at: None,
                    rate_limit_per_minute: 120,
                },
            )
            .await
        }
    };
    let (_, reader) = key(vec!["activities:read".into()]).await?;
    let (_, other) = key(vec!["courses:read".into()]).await?;

    app.get(format!("/api/v1/courses/{}/activities", course.id))
        .token(&other)
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/courses/{}/activities", course.id))
        .token(&reader)
        .await
        .assert_ok()
        .assert_json_path("data.0.kind", "choice");
    let results = app
        .get(format!("/api/v1/activities/{}/choice-results", poll.id))
        .token(&reader)
        .await;
    let body = results.assert_ok().assert_json_path("data.0.answers", 1).text();
    assert!(!body.contains(&voter.name));

    let foreign = support::fixture().await?;
    let foreign_poll = activity(&foreign, "choice", json!({})).await?;
    app.get(format!("/api/v1/activities/{}/choice-results", foreign_poll.id))
        .token(&reader)
        .await
        .assert_not_found();

    Ok(())
}
