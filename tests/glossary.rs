#[path = "support/collaboration.rs"]
mod support;

use app::models::{GlossaryEntry, Lesson, PageActivity, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use support::*;

async fn add(app: &Application, url: &str, user: &User, concept: &str, definition: &str) {
    app.post(format!("{url}/entries"))
        .acting_as(user)
        .form([("concept", concept), ("definition", definition), ("aliases", "")])
        .await
        .assert_redirect();
}

#[laravel::test]
async fn learner_entries_wait_for_approval_and_count_towards_completion(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(&fixture, "glossary", json!({ "approval_required": true })).await?;
    let mut module = module(&fixture.course, &glossary).await?;
    laravel::model::update!(module {
        completion: json!({ "mode": "automatic", "entries": 1 })
    })
    .await?;
    let author = learner(&fixture.course).await?;
    let reader = learner(&fixture.course).await?;
    let url = url(&fixture, &glossary);

    add(&app, &url, &author, "Scaffolding", "Temporary support").await;
    let entry = GlossaryEntry::query().first_or_fail().await?;
    assert!(!entry.approved);
    app.get(&url)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("entries", 0);
    app.get(&url)
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("entries", 1);
    assert!(!completed(&fixture.course, &glossary, &author).await?);

    app.put(format!("{url}/entries/{}/approval", entry.id))
        .acting_as(&reader)
        .form([("approved", "1")])
        .await
        .assert_not_found();
    app.put(format!("{url}/entries/{}/approval", entry.id))
        .acting_as(&fixture.teacher)
        .form([("approved", "1")])
        .await
        .assert_redirect();

    app.get(&url)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .has_count("entries", 1);
    assert!(completed(&fixture.course, &glossary, &author).await?);
    assert_eq!(events("glossary.entry_approved").await?, 1);

    Ok(())
}

#[laravel::test]
async fn search_letters_and_ratings_work(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(
        &fixture,
        "glossary",
        json!({ "approval_required": false, "allow_ratings": true }),
    )
    .await?;
    let author = learner(&fixture.course).await?;
    let rater = learner(&fixture.course).await?;
    let url = url(&fixture, &glossary);
    add(&app, &url, &author, "Rubric", "A scoring guide").await;
    add(&app, &url, &author, "Outcome", "What learners can do").await;

    app.get(format!("{url}?search=scoring"))
        .acting_as(&rater)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.concept", "Rubric");
    app.get(format!("{url}?letter=O"))
        .acting_as(&rater)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.concept", "Outcome");

    let rubric = GlossaryEntry::query()
        .filter(GlossaryEntry::concept.eq("Rubric"))
        .first_or_fail()
        .await?;
    app.post(format!("{url}/entries/{}/ratings", rubric.id))
        .acting_as(&author)
        .form([("rating", "5")])
        .await
        .assert_invalid(&["rating"]);
    app.post(format!("{url}/entries/{}/ratings", rubric.id))
        .acting_as(&rater)
        .form([("rating", "4")])
        .await
        .assert_redirect();
    assert_eq!(grade(reload(&glossary).await?.assessment_id, &author).await?, Some(80));

    Ok(())
}

#[laravel::test]
async fn approved_terms_auto_link_into_lessons_only_when_opted_in(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(&fixture, "glossary", json!({ "auto_link": false })).await?;
    let lesson = create!(Lesson {
        section: &fixture.section,
        title: "Assessment",
        slug: "assessment",
        content: "Every course needs a rubric. `rubric` in code stays plain.",
        position: 0,
    })
    .await?;
    let learner = learner(&fixture.course).await?;
    add(
        &app,
        &url(&fixture, &glossary),
        &fixture.teacher,
        "Rubric",
        "A scoring guide",
    )
    .await;
    let lesson_url = format!("/learn/{}/lessons/{}", fixture.course.slug, lesson.id);

    let response = app.get(&lesson_url).acting_as(&learner).await;
    let html = response
        .assert_inertia()
        .prop("lesson.html")
        .cloned()
        .unwrap_or_default();
    assert!(!html.as_str().unwrap_or_default().contains("glossary-link"));

    let mut glossary = reload(&glossary).await?;
    laravel::model::update!(glossary {
        settings: json!({ "auto_link": true })
    })
    .await?;
    let response = app.get(&lesson_url).acting_as(&learner).await;
    let html = response
        .assert_inertia()
        .prop("lesson.html")
        .cloned()
        .unwrap_or_default();
    let html = html.as_str().unwrap_or_default();
    assert_eq!(html.matches("glossary-link").count(), 1);
    assert!(html.contains(&format!("/glossaries/{}?entry=", glossary.id)));
    assert!(html.contains("<code>rubric</code>"));

    let page = create!(PageActivity {
        course_id: fixture.course.id,
        title: "Reading",
        body: "A rubric helps."
    })
    .await?;
    app::actions::activities::outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.section,
        "page",
        Some(page.id),
        None,
    )
    .await?;
    let response = app
        .get(format!("/learn/{}/pages/{}", fixture.course.slug, page.id))
        .acting_as(&learner)
        .await;
    let html = response.assert_inertia().prop("page.html").cloned().unwrap_or_default();
    assert!(html.as_str().unwrap_or_default().contains("glossary-link"));

    Ok(())
}

#[laravel::test]
async fn definitions_and_terms_cannot_inject_script(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(
        &fixture,
        "glossary",
        json!({ "approval_required": false, "auto_link": true }),
    )
    .await?;
    let author = learner(&fixture.course).await?;
    let url = url(&fixture, &glossary);
    add(
        &app,
        &url,
        &author,
        "<img src=x onerror=alert(1)>",
        "<script>alert(1)</script>[x](javascript:alert(2))",
    )
    .await;

    let response = app.get(&url).acting_as(&author).await;
    let html = response
        .assert_inertia()
        .prop("entries.0.html")
        .cloned()
        .unwrap_or_default();
    let html = html.as_str().unwrap_or_default();
    assert!(!html.contains("<script"));
    assert!(!html.contains("href=\"javascript"), "{html}");

    let lesson = create!(Lesson {
        section: &fixture.section,
        title: "L",
        slug: "l",
        content: "Plain <img src=x onerror=alert(1)> text",
        position: 0
    })
    .await?;
    let response = app
        .get(format!("/learn/{}/lessons/{}", fixture.course.slug, lesson.id))
        .acting_as(&author)
        .await;
    let html = response
        .assert_inertia()
        .prop("lesson.html")
        .cloned()
        .unwrap_or_default();
    assert!(!html.as_str().unwrap_or_default().contains("onerror"));

    Ok(())
}

#[laravel::test]
async fn moodle_xml_round_trips_and_only_staff_export(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(&fixture, "glossary", json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let setup = setup_url(&fixture, &glossary);
    add(
        &app,
        &url(&fixture, &glossary),
        &fixture.teacher,
        "Rubric & scale",
        "A <b>scoring</b> guide",
    )
    .await;

    app.get(format!("{setup}/glossary-export"))
        .acting_as(&learner)
        .await
        .assert_not_found();
    let response = app
        .get(format!("{setup}/glossary-export"))
        .acting_as(&fixture.teacher)
        .await;
    let xml = response.assert_ok().text();
    assert!(xml.contains("<CONCEPT>Rubric &amp; scale</CONCEPT>"));

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("glossary.xml");
    std::fs::write(&path, xml.replace("Rubric &amp; scale", "Imported term"))?;
    app.post(format!("{setup}/glossary-import"))
        .acting_as(&fixture.teacher)
        .attach("file", Attachment::from_path(&path))
        .await
        .assert_redirect();
    assert!(
        GlossaryEntry::query()
            .filter(GlossaryEntry::concept.eq("Imported term"))
            .exists()
            .await?
    );

    std::fs::write(&path, "<!DOCTYPE x [<!ENTITY a \"b\">]><GLOSSARY/>")?;
    app.post(format!("{setup}/glossary-import"))
        .acting_as(&fixture.teacher)
        .attach("file", Attachment::from_path(&path))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn hidden_glossaries_404_and_strangers_are_kept_out(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let glossary = activity(&fixture, "glossary", json!({})).await?;
    let learner = learner(&fixture.course).await?;
    let stranger = User::factory().create().await?;
    app.get(url(&fixture, &glossary))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    restrict_hidden(&fixture.course, &glossary).await?;
    app.get(url(&fixture, &glossary))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.post(format!("{}/entries", url(&fixture, &glossary)))
        .acting_as(&learner)
        .form([("concept", "Term"), ("definition", "Def")])
        .await
        .assert_not_found();

    Ok(())
}
