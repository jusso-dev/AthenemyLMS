#[path = "support/collaboration.rs"]
mod support;

use app::models::{CollaborativeActivity, DatabaseEntry, DatabaseField, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn designed(
    fixture: &Fixture,
    settings: serde_json::Value,
) -> laravel::Result<(CollaborativeActivity, Vec<DatabaseField>)> {
    let db = activity(fixture, "database", settings).await?;
    let mut fields = Vec::new();
    for (position, (name, kind, options, required)) in [
        ("Title", "text", json!([]), true),
        ("Type", "menu", json!(["Game", "Quiz"]), false),
        ("Minutes", "number", json!([]), false),
        ("Link", "url", json!([]), false),
        ("Picture", "image", json!([]), false),
    ]
    .into_iter()
    .enumerate()
    {
        fields.push(
            create!(DatabaseField {
                activity_id: db.id,
                name,
                kind,
                options,
                required,
                position: position as i32,
            })
            .await?,
        );
    }
    Ok((db, fields))
}

fn field(fields: &[DatabaseField], name: &str) -> String {
    format!("fields[{}]", fields.iter().find(|field| field.name == name).unwrap().id)
}

async fn add(
    app: &Application,
    url: &str,
    user: &User,
    fields: &[DatabaseField],
    title: &str,
    kind: &str,
) -> laravel::testing::TestResponse {
    app.post(format!("{url}/entries"))
        .acting_as(user)
        .form([
            (field(fields, "Title"), title.to_owned()),
            (field(fields, "Type"), kind.to_owned()),
            (field(fields, "Minutes"), "15".to_owned()),
        ])
        .await
}

#[laravel::test]
async fn entries_validate_complete_and_search(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (db, fields) = designed(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &db);

    add(&app, &url, &learner, &fields, "Escape room", "Puzzle")
        .await
        .assert_invalid(&[&field(&fields, "Type").replace("fields[", "fields.").replace(']', "")]);
    app.post(format!("{url}/entries"))
        .acting_as(&learner)
        .form([
            (field(&fields, "Title"), "Link test".to_owned()),
            (field(&fields, "Link"), "javascript:alert(1)".to_owned()),
        ])
        .await
        .assert_invalid(&[&format!("fields.{}", fields[3].id)]);
    add(&app, &url, &learner, &fields, "Escape room", "Game")
        .await
        .assert_redirect();
    add(&app, &url, &learner, &fields, "Pop quiz", "Quiz")
        .await
        .assert_redirect();

    assert!(
        completed(&fixture.course, &db, &learner).await?,
        "default rule: one entry"
    );
    assert_eq!(events("database.entry_added").await?, 2);
    app.get(format!("{url}?search=escape"))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .has_count("entries", 1);

    Ok(())
}

#[laravel::test]
async fn approval_hides_entries_from_others_until_approved(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (db, fields) = designed(&fixture, json!({ "approval_required": true })).await?;
    let (author, other) = (learner(&fixture.course).await?, learner(&fixture.course).await?);
    let url = url(&fixture, &db);
    add(&app, &url, &author, &fields, "Draft idea", "Game")
        .await
        .assert_redirect();
    let entry = DatabaseEntry::query().first_or_fail().await?;

    app.get(&url)
        .acting_as(&other)
        .await
        .assert_inertia()
        .has_count("entries", 0);
    app.get(format!("{url}?entry={}", entry.id))
        .acting_as(&other)
        .await
        .assert_inertia()
        .has_count("entries", 0);
    app.post(format!("{url}/entries/{}/comments", entry.id))
        .acting_as(&other)
        .form([("body", "hi")])
        .await
        .assert_not_found();
    app.put(format!("{url}/entries/{}/approval", entry.id))
        .acting_as(&other)
        .form([("approved", "1")])
        .await
        .assert_not_found();

    app.put(format!("{url}/entries/{}/approval", entry.id))
        .acting_as(&fixture.teacher)
        .form([("approved", "1")])
        .await
        .assert_redirect();
    app.get(&url)
        .acting_as(&other)
        .await
        .assert_inertia()
        .has_count("entries", 1);

    Ok(())
}

#[laravel::test]
async fn csv_round_trips_neutralises_formulas_and_is_staff_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (db, fields) = designed(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let url = url(&fixture, &db);
    add(&app, &url, &learner, &fields, "=HYPERLINK(\"http://evil\")", "Game")
        .await
        .assert_redirect();

    let export = format!("{}/database-export", setup_url(&fixture, &db));
    app.get(&export).acting_as(&learner).await.assert_not_found();
    let csv = app.get(&export).acting_as(&fixture.teacher).await;
    let csv = csv.assert_ok().text();
    assert!(csv.contains("'=HYPERLINK"));

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("import.csv");
    std::fs::write(&path, "Title,Type,Minutes\nImported one,Quiz,5\nImported two,Game,\n")?;
    app.post(format!("{}/database-import", setup_url(&fixture, &db)))
        .acting_as(&fixture.teacher)
        .attach("file", Attachment::from_path(&path))
        .await
        .assert_redirect();
    assert_eq!(DatabaseEntry::query().count().await?, 3);

    std::fs::write(&path, "Title,Type\nBad,Nope\n")?;
    app.post(format!("{}/database-import", setup_url(&fixture, &db)))
        .acting_as(&fixture.teacher)
        .attach("file", Attachment::from_path(&path))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn images_are_stored_privately_and_only_served_to_readers(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (db, fields) = designed(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let stranger = User::factory().create().await?;
    let url = url(&fixture, &db);
    let dir = tempfile::tempdir()?;
    let png = dir.path().join("pic.png");
    std::fs::write(&png, [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])?;
    let exe = dir.path().join("pic.exe");
    std::fs::write(&exe, b"MZ")?;
    let file_key = format!("files[{}]", fields[4].id);

    app.post(format!("{url}/entries"))
        .acting_as(&learner)
        .attach(&file_key, Attachment::from_path(&exe))
        .form([(field(&fields, "Title"), "Bad".to_owned())])
        .await
        .assert_invalid(&[&format!("files.{}", fields[4].id)]);
    app.post(format!("{url}/entries"))
        .acting_as(&learner)
        .attach(&file_key, Attachment::from_path(&png))
        .form([(field(&fields, "Title"), "With picture".to_owned())])
        .await
        .assert_redirect();
    let entry = DatabaseEntry::query().first_or_fail().await?;
    let file_url = format!("{url}/entries/{}/files/{}", entry.id, fields[4].id);

    app.get(&file_url).acting_as(&learner).await.assert_ok();
    app.get(&file_url).acting_as(&stranger).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn hidden_databases_404_by_direct_url(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (db, fields) = designed(&fixture, json!({})).await?;
    let learner = learner(&fixture.course).await?;
    restrict_hidden(&fixture.course, &db).await?;
    app.get(url(&fixture, &db)).acting_as(&learner).await.assert_not_found();
    add(&app, &url(&fixture, &db), &learner, &fields, "Sneaky", "Game")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn dates_and_numbers_are_validated(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let db = activity(&fixture, "database", json!({})).await?;
    let when = create!(DatabaseField {
        activity_id: db.id,
        name: "When",
        kind: "date",
        options: json!([]),
        position: 0
    })
    .await?;
    let learner = learner(&fixture.course).await?;
    app.post(format!("{}/entries", url(&fixture, &db)))
        .acting_as(&learner)
        .form([(format!("fields[{}]", when.id), "2026-02-30".to_owned())])
        .await
        .assert_invalid(&[&format!("fields.{}", when.id)]);
    app.post(format!("{}/entries", url(&fixture, &db)))
        .acting_as(&learner)
        .form([(format!("fields[{}]", when.id), "2026-02-28".to_owned())])
        .await
        .assert_redirect();
    Ok(())
}
