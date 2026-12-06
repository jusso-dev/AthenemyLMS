#[path = "support/collaboration.rs"]
mod support;

use app::actions::collaboration::wiki;
use app::models::{User, WikiPage, WikiSubwiki, WikiVersion};
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn edit_and_save(app: &Application, base: &str, subwiki: i64, user: &User, title: &str, body: &str) -> WikiPage {
    app.get(format!("{base}/s/{subwiki}/edit?page={}", title.replace(' ', "+")))
        .acting_as(user)
        .await
        .assert_ok();
    let page = WikiPage::query()
        .filter(WikiPage::subwiki_id.eq(subwiki) & WikiPage::title.eq(title))
        .first_or_fail()
        .await
        .unwrap();
    app.put(format!("{base}/s/{subwiki}/pages/{}", page.id))
        .acting_as(user)
        .form([("body", body.to_owned()), ("version", page.version.to_string())])
        .await
        .assert_redirect();
    WikiPage::find_or_fail(page.id).await.unwrap()
}

#[laravel::test]
async fn pages_link_keep_history_diff_and_restore(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let notes = activity(&fixture, "wiki", json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let base = url(&fixture, &notes);
    let subwiki = wiki::subwiki(notes.id, 0, 0).await?;

    edit_and_save(
        &app,
        &base,
        subwiki.id,
        &learner,
        "Home",
        "Start at [[Getting started]].",
    )
    .await;
    let page = edit_and_save(
        &app,
        &base,
        subwiki.id,
        &fixture.teacher,
        "Home",
        "Start at [[Getting started]].\nSecond line.",
    )
    .await;
    assert_eq!(page.version, 2);
    assert_eq!(events("wiki.page_updated").await?, 2);

    let response = app.get(&base).acting_as(&learner).await;
    let html = response.assert_inertia().prop("page.html").cloned().unwrap_or_default();
    assert!(
        html.as_str()
            .unwrap_or_default()
            .contains("page=Getting+started&amp;new=1")
    );

    let history = format!("{base}/s/{}/pages/{}/history", subwiki.id, page.id);
    app.get(&history)
        .acting_as(&learner)
        .await
        .assert_inertia()
        .has_count("versions", 2)
        .equals("diff.1.kind", "added")
        .equals("diff.1.text", "Second line.");

    app.post(format!("{base}/s/{}/pages/{}/restore", subwiki.id, page.id))
        .acting_as(&learner)
        .form([("version", "1")])
        .await
        .assert_redirect();
    let restored = WikiPage::find_or_fail(page.id).await?;
    assert_eq!(restored.version, 3);
    assert_eq!(restored.body, "Start at [[Getting started]].");
    assert_eq!(
        WikiVersion::query().count().await?,
        3,
        "restoring adds a version instead of rewriting history"
    );

    Ok(())
}

#[laravel::test]
async fn the_edit_lease_and_stale_versions_block_overwrites(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let notes = activity(&fixture, "wiki", json!({})).await?;
    let (alice, bob) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let base = url(&fixture, &notes);
    let subwiki = wiki::subwiki(notes.id, 0, 0).await?;

    app.get(format!("{base}/s/{}/edit?page=Home", subwiki.id))
        .acting_as(&alice)
        .await
        .assert_ok();
    let page = WikiPage::query().first_or_fail().await?;
    app.get(format!("{base}/s/{}/edit?page=Home", subwiki.id))
        .acting_as(&bob)
        .await
        .assert_inertia()
        .equals("locked_by.name", alice.name.as_str());
    app.put(format!("{base}/s/{}/pages/{}", subwiki.id, page.id))
        .acting_as(&bob)
        .form([("body", "Bob's text"), ("version", "0")])
        .await
        .assert_invalid(&["body"]);

    app.put(format!("{base}/s/{}/pages/{}", subwiki.id, page.id))
        .acting_as(&alice)
        .form([("body", "Alice's text"), ("version", "0")])
        .await
        .assert_redirect();
    app.put(format!("{base}/s/{}/pages/{}", subwiki.id, page.id))
        .acting_as(&bob)
        .form([("body", "Bob's late text"), ("version", "0")])
        .await
        .assert_invalid(&["body"]);
    assert_eq!(WikiPage::find_or_fail(page.id).await?.body, "Alice's text");

    app.travel(11.minutes());
    app.get(format!("{base}/s/{}/edit?page=Home", subwiki.id))
        .acting_as(&bob)
        .await
        .assert_inertia()
        .equals("locked_by", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn individual_wikis_are_private_to_their_learner(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let notes = activity(&fixture, "wiki", json!({ "mode": "individual" })).await?;
    let (alice, bob) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let base = url(&fixture, &notes);

    app.get(&base).acting_as(&alice).await.assert_ok();
    let alices = WikiSubwiki::query()
        .filter(WikiSubwiki::user_id.eq(alice.id))
        .first_or_fail()
        .await?;
    edit_and_save(&app, &base, alices.id, &alice, "Home", "My private notes").await;

    app.get(format!("{base}?user={}", alice.id))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("{base}/s/{}", alices.id))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("{base}/s/{}/edit?page=Home", alices.id))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("{base}/s/{}", alices.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn separate_groups_get_their_own_wiki(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    separate_groups(&fixture.course).await?;
    let notes = activity(&fixture, "wiki", json!({})).await?;
    let (red, blue) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let red_group = group(&fixture.course, "Red", &[&red]).await?;
    group(&fixture.course, "Blue", &[&blue]).await?;
    let base = url(&fixture, &notes);

    app.get(&base).acting_as(&red).await.assert_ok();
    let reds = WikiSubwiki::query()
        .filter(WikiSubwiki::group_id.eq(red_group.id))
        .first_or_fail()
        .await?;
    edit_and_save(&app, &base, reds.id, &red, "Home", "Red team plan").await;

    app.get(format!("{base}?group={}", red_group.id))
        .acting_as(&blue)
        .await
        .assert_not_found();
    app.get(format!("{base}/s/{}/edit?page=Home", reds.id))
        .acting_as(&blue)
        .await
        .assert_not_found();
    let response = app.get(&base).acting_as(&blue).await;
    assert!(!response.assert_ok().text().contains("Red team plan"));

    Ok(())
}

#[laravel::test]
async fn wiki_markup_is_sanitised_and_hidden_wikis_404(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let notes = activity(&fixture, "wiki", json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let base = url(&fixture, &notes);
    let subwiki = wiki::subwiki(notes.id, 0, 0).await?;
    edit_and_save(
        &app,
        &base,
        subwiki.id,
        &learner,
        "Home",
        "<script>alert(1)</script> [[x|y](javascript:alert(1))]]",
    )
    .await;

    let response = app.get(&base).acting_as(&learner).await;
    let html = response.assert_inertia().prop("page.html").cloned().unwrap_or_default();
    let html = html.as_str().unwrap_or_default();
    assert!(!html.contains("<script"));
    assert!(!html.contains("href=\"javascript"));

    restrict_hidden(&fixture.course, &notes).await?;
    app.get(&base).acting_as(&learner).await.assert_not_found();

    Ok(())
}
