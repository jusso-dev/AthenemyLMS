use std::io::Write;

use app::models::{
    Course, CourseSection, Enrollment, EnrollmentStatus, ExternalPackage, ExternalPackageAttempt, Lesson,
    LessonProgress, User,
};
use app::support::scorm;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

const SAMPLE: &str = "database/fixtures/scorm/sample.zip";

struct Fixture {
    teacher: User,
    learner: User,
    course: Course,
    lesson: Lesson,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = create!(Course::factory() { instructor: &teacher }).await?;
    let section = create!(CourseSection::factory() { course: &course }).await?;
    let lesson = create!(Lesson::factory() { section: &section }).await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;

    Ok(Fixture {
        teacher,
        learner,
        course,
        lesson,
    })
}

async fn upload(app: &Application, fixture: &Fixture) -> laravel::Result<ExternalPackage> {
    let lesson_id = fixture.lesson.id.to_string();
    app.post(format!("/dashboard/courses/{}/packages", fixture.course.slug))
        .acting_as(&fixture.teacher)
        .attach("package", Attachment::from_path(SAMPLE))
        .form([("lesson_id", lesson_id.as_str())])
        .await
        .assert_redirect();

    ExternalPackage::query()
        .filter(ExternalPackage::course_id.eq(fixture.course.id))
        .first_or_fail()
        .await
}

async fn launch(app: &Application, fixture: &Fixture, package: &ExternalPackage) -> Value {
    app.post(format!(
        "/learn/{}/packages/{}/sessions",
        fixture.course.slug, package.id
    ))
    .acting_as(&fixture.learner)
    .await
    .assert_ok()
    .json()
}

fn prepare(bytes: &[u8]) -> Result<scorm::PreparedPackage, String> {
    let staging = tempfile::tempdir().unwrap();
    scorm::prepare(std::io::Cursor::new(bytes), staging.path())
}

fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    for (name, contents) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(contents).unwrap();
    }

    writer.finish().unwrap().into_inner()
}

const MANIFEST: &str = r#"<?xml version="1.0"?>
<manifest identifier="m"><metadata><schema>ADL SCORM</schema><schemaversion>1.2</schemaversion></metadata>
<organizations default="o"><organization identifier="o"><title>T</title><item identifier="i" identifierref="r"/></organization></organizations>
<resources><resource identifier="r" href="index.html"/></resources></manifest>"#;

#[test]
fn the_sample_package_is_valid() {
    let bytes = std::fs::read(SAMPLE).unwrap();
    let prepared = prepare(&bytes).unwrap();

    assert_eq!(prepared.manifest.launch_path, "index.html");
    assert_eq!(prepared.manifest.title, "Athenemy Sample SCO");
    assert!(prepared.assets.contains("assets/app.js"));
}

#[test]
fn manifests_with_path_traversal_are_rejected() {
    let traversal = zip_with(&[
        ("imsmanifest.xml", MANIFEST.as_bytes()),
        ("../evil.html", b"x"),
        ("index.html", b"x"),
    ]);
    assert!(prepare(&traversal).unwrap_err().contains("unsupported asset path"));

    let absolute = zip_with(&[("imsmanifest.xml", MANIFEST.as_bytes()), ("/etc/passwd", b"x")]);
    assert!(prepare(&absolute).is_err());

    let backslash = zip_with(&[("imsmanifest.xml", MANIFEST.as_bytes()), ("a\\..\\b.html", b"x")]);
    assert!(prepare(&backslash).is_err());

    let launch_escape = MANIFEST.replace("href=\"index.html\"", "href=\"../index.html\"");
    let escape = zip_with(&[("imsmanifest.xml", launch_escape.as_bytes()), ("index.html", b"x")]);
    assert!(prepare(&escape).is_err());

    let external = MANIFEST.replace("href=\"index.html\"", "href=\"https://evil.test/index.html\"");
    let external = zip_with(&[("imsmanifest.xml", external.as_bytes()), ("index.html", b"x")]);
    assert!(prepare(&external).is_err());
}

#[test]
fn manifests_must_be_present_single_sco_and_entity_free() {
    let missing = zip_with(&[("index.html", b"x")]);
    assert!(prepare(&missing).unwrap_err().contains("imsmanifest.xml"));

    let doctype = format!(
        "<!DOCTYPE manifest [<!ENTITY x \"y\">]>{}",
        MANIFEST.replace("<?xml version=\"1.0\"?>", "")
    );
    let doctype = zip_with(&[("imsmanifest.xml", doctype.as_bytes()), ("index.html", b"x")]);
    assert!(prepare(&doctype).unwrap_err().contains("document type"));

    let two = MANIFEST
        .replace(
            r#"<item identifier="i" identifierref="r"/>"#,
            r#"<item identifier="i" identifierref="r"/><item identifier="j" identifierref="r2"/>"#,
        )
        .replace(
            "</resources>",
            r#"<resource identifier="r2" href="two.html"/></resources>"#,
        );
    let two = zip_with(&[
        ("imsmanifest.xml", two.as_bytes()),
        ("index.html", b"x"),
        ("two.html", b"x"),
    ]);
    assert!(prepare(&two).unwrap_err().contains("single-SCO"));

    let scorm2004 = MANIFEST.replace(
        "<schemaversion>1.2</schemaversion>",
        "<schemaversion>2004 4th Edition</schemaversion>",
    );
    let scorm2004 = zip_with(&[("imsmanifest.xml", scorm2004.as_bytes()), ("index.html", b"x")]);
    assert!(prepare(&scorm2004).unwrap_err().contains("SCORM 1.2"));

    let missing_launch = zip_with(&[("imsmanifest.xml", MANIFEST.as_bytes())]);
    assert!(prepare(&missing_launch).unwrap_err().contains("launch file"));
}

#[test]
fn zip_bombs_are_rejected_by_the_extracted_size_limit() {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("imsmanifest.xml", deflated).unwrap();
    writer.write_all(MANIFEST.as_bytes()).unwrap();
    writer.start_file("index.html", deflated).unwrap();
    let chunk = vec![0u8; 1024 * 1024];
    for _ in 0..17 {
        writer.write_all(&chunk).unwrap();
    }
    let bomb = writer.finish().unwrap().into_inner();

    assert!(bomb.len() < 1024 * 1024);
    assert!(prepare(&bomb).unwrap_err().contains("size limit"));
}

#[test]
fn cmi_values_are_validated() {
    let valid = std::collections::BTreeMap::from([
        ("cmi.core.lesson_status".to_string(), "passed".to_string()),
        ("cmi.core.score.raw".to_string(), "85".to_string()),
        ("cmi.core.session_time".to_string(), "0001:02:03.5".to_string()),
    ]);
    assert!(scorm::validate_cmi(&valid).is_ok());
    assert_eq!(scorm::time_seconds("0001:02:03.5"), Some(3723));

    let bad_status = std::collections::BTreeMap::from([("cmi.core.lesson_status".to_string(), "done".to_string())]);
    assert!(scorm::validate_cmi(&bad_status).is_err());

    let unknown = std::collections::BTreeMap::from([("cmi.core.student_id".to_string(), "1".to_string())]);
    assert!(scorm::validate_cmi(&unknown).is_err());

    let out_of_range = std::collections::BTreeMap::from([("cmi.core.score.raw".to_string(), "150".to_string())]);
    assert!(scorm::validate_cmi(&out_of_range).is_err());
}

#[laravel::test]
async fn guests_and_other_teachers_cannot_manage_packages(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let stranger = User::factory().instructor().create().await?;
    let url = format!("/dashboard/courses/{}/packages", fixture.course.slug);

    app.get(&url).await.assert_redirect_to("/login");
    app.get(&url).acting_as(&stranger).await.assert_not_found();
    app.get(&url).acting_as(&fixture.learner).await.assert_not_found();
    app.post(&url)
        .acting_as(&stranger)
        .attach("package", Attachment::from_path(SAMPLE))
        .await
        .assert_not_found();
    app.get(&url)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("scorm/Packages");

    Ok(())
}

#[laravel::test]
async fn teachers_upload_a_package_to_private_storage(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;

    assert_eq!(package.status, "ready");
    assert_eq!(package.lesson_id, Some(fixture.lesson.id));
    assert_eq!(package.launch_path.as_deref(), Some("index.html"));

    let storage_key = package.storage_key.clone().unwrap();
    disk.assert_exists(&format!("{storage_key}/assets/app.js")).await;
    disk.assert_exists(&format!("{storage_key}/imsmanifest.xml")).await;

    let package_id = package.id;
    app.delete(format!(
        "/dashboard/courses/{}/packages/{package_id}",
        fixture.course.slug
    ))
    .acting_as(&fixture.teacher)
    .await
    .assert_redirect();

    disk.assert_missing(&format!("{storage_key}/assets/app.js")).await;
    app.assert_database_missing("external_packages", json!({ "id": package_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn invalid_uploads_are_rejected_with_a_message(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let traversal = zip_with(&[
        ("imsmanifest.xml", MANIFEST.as_bytes()),
        ("../evil.html", b"x"),
        ("index.html", b"x"),
    ]);

    app.post(format!("/dashboard/courses/{}/packages", fixture.course.slug))
        .acting_as(&fixture.teacher)
        .attach("package", Attachment::from_data(traversal, "evil.zip"))
        .await
        .assert_invalid(&["package"]);

    app.assert_database_count("external_packages", 0).await;

    Ok(())
}

#[laravel::test]
async fn learners_need_an_enrolment_to_launch(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let outsider = User::factory().create().await?;

    app.get(format!("/learn/{}/packages/{}", fixture.course.slug, package.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!(
        "/learn/{}/packages/{}/sessions",
        fixture.course.slug, package.id
    ))
    .acting_as(&outsider)
    .await
    .assert_not_found();
    app.get(format!("/learn/{}/packages/{}", fixture.course.slug, package.id))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("scorm/Player");

    Ok(())
}

#[laravel::test]
async fn content_is_sandboxed_and_paths_are_normalised(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let token = session["token"].as_str().unwrap();

    app.get(format!("/scorm/content/{token}/index.html"))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/html")
        .assert_header_contains("content-security-policy", "sandbox allow-scripts allow-forms")
        .assert_header("cache-control", "private, no-store, max-age=0")
        .assert_see("window.API")
        .assert_see("LMSInitialize");

    app.get(format!("/scorm/content/{token}/assets/app.js"))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "javascript");

    app.get(format!("/scorm/content/{token}/../../.env"))
        .await
        .assert_not_found();
    app.get(format!("/scorm/content/{token}/assets/%2e%2e/%2e%2e/imsmanifest.xml"))
        .await
        .assert_not_found();
    app.get(format!("/scorm/content/{}/index.html", "a".repeat(64)))
        .await
        .assert_not_found();

    update!(ExternalPackage::query().filter(ExternalPackage::id.eq(package.id)) { status: "disabled" }).await?;
    app.get(format!("/scorm/content/{token}/index.html"))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn commits_save_progress_and_reject_stale_sequences(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let commit_url = session["commit_url"].as_str().unwrap().to_string();

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 2,
            "cmi": {
                "cmi.core.lesson_status": "incomplete",
                "cmi.core.lesson_location": "page-3",
                "cmi.suspend_data": "bookmark-a",
                "cmi.core.session_time": "00:02:00",
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "saved": true }));

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 1, "cmi": { "cmi.suspend_data": "older" } }))
        .await
        .assert_status(409);

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 3, "cmi": { "cmi.core.lesson_status": "finished" } }))
        .await
        .assert_unprocessable();

    let other = User::factory().create().await?;
    app.post(&commit_url)
        .acting_as(&other)
        .json(json!({ "sequence": 9, "cmi": {} }))
        .await
        .assert_not_found();

    let attempt = ExternalPackageAttempt::query()
        .filter(ExternalPackageAttempt::user_id.eq(fixture.learner.id))
        .first_or_fail()
        .await?;
    assert_eq!(attempt.completion_status, "incomplete");
    assert_eq!(attempt.suspend_data.as_deref(), Some("bookmark-a"));
    assert_eq!(attempt.lesson_location.as_deref(), Some("page-3"));
    assert_eq!(attempt.total_time_seconds, 120);

    Ok(())
}

#[laravel::test]
async fn sessions_expire(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let token = session["token"].as_str().unwrap().to_string();

    app.travel(9.hours());

    app.post(format!("/scorm/sessions/{token}/commit"))
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 1, "cmi": { "cmi.core.lesson_status": "incomplete" } }))
        .await
        .assert_status(410);
    app.get(format!("/scorm/content/{token}/index.html"))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn relaunching_resumes_saved_state_and_accumulates_time(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;

    let first = launch(&app, &fixture, &package).await;
    let first_token = first["token"].as_str().unwrap().to_string();
    app.post(format!("/scorm/sessions/{first_token}/commit"))
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 1,
            "cmi": { "cmi.core.lesson_location": "slide-7", "cmi.suspend_data": "s=7", "cmi.core.session_time": "00:01:30" },
        }))
        .await
        .assert_ok();

    let second = launch(&app, &fixture, &package).await;
    let second_token = second["token"].as_str().unwrap().to_string();

    app.get(format!("/scorm/content/{first_token}/index.html"))
        .await
        .assert_not_found();
    app.get(format!("/scorm/content/{second_token}/index.html"))
        .await
        .assert_ok()
        .assert_see("slide-7")
        .assert_see("\"cmi.core.entry\":\"resume\"")
        .assert_see("\"cmi.core.total_time\":\"0000:01:30\"");

    app.post(format!("/scorm/sessions/{second_token}/commit"))
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 1, "cmi": { "cmi.core.session_time": "00:00:45" } }))
        .await
        .assert_ok();

    let attempt = ExternalPackageAttempt::query()
        .filter(ExternalPackageAttempt::user_id.eq(fixture.learner.id))
        .first_or_fail()
        .await?;
    assert_eq!(attempt.total_time_seconds, 135);
    assert_eq!(attempt.lesson_location.as_deref(), Some("slide-7"));

    Ok(())
}

#[laravel::test]
async fn passing_the_package_completes_its_lesson(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let commit_url = session["commit_url"].as_str().unwrap().to_string();

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 1,
            "finish": true,
            "cmi": { "cmi.core.lesson_status": "passed", "cmi.core.score.raw": "90", "cmi.core.score.max": "100" },
        }))
        .await
        .assert_ok();

    let progress = LessonProgress::query()
        .filter(LessonProgress::user_id.eq(fixture.learner.id) & LessonProgress::lesson_id.eq(fixture.lesson.id))
        .first_or_fail()
        .await?;
    assert!(progress.completed_at.is_some());

    let attempt = ExternalPackageAttempt::query()
        .filter(ExternalPackageAttempt::user_id.eq(fixture.learner.id))
        .first_or_fail()
        .await?;
    assert_eq!(attempt.success_status.as_deref(), Some("passed"));
    assert_eq!(attempt.score_scaled, Some(0.9));

    app.assert_database_has(
        "learning_events",
        json!({ "type": "lesson.completed", "user_id": fixture.learner.id, "course_id": fixture.course.id }),
    )
    .await;

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 2, "cmi": { "cmi.core.lesson_status": "failed" } }))
        .await
        .assert_ok();

    let progress = LessonProgress::find_or_fail(progress.id).await?;
    assert!(progress.completed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn suspended_learners_cannot_commit(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let commit_url = session["commit_url"].as_str().unwrap().to_string();

    update!(Enrollment::query().filter(Enrollment::user_id.eq(fixture.learner.id)) {
        status: EnrollmentStatus::Suspended,
    })
    .await?;

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({ "sequence": 1, "cmi": { "cmi.core.lesson_status": "passed" } }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn commits_keep_empty_string_values_like_real_runtimes_send(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;
    let session = launch(&app, &fixture, &package).await;
    let commit_url = session["commit_url"].as_str().unwrap().to_string();

    app.post(&commit_url)
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 1,
            "finish": true,
            "cmi": {
                "cmi.core.lesson_status": "passed",
                "cmi.core.exit": "",
                "cmi.core.score.raw": "90",
                "cmi.core.score.min": "",
                "cmi.core.score.max": "",
                "cmi.core.lesson_location": "",
                "cmi.suspend_data": "",
                "cmi.core.session_time": "00:05:00",
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "saved": true }));

    let attempt = ExternalPackageAttempt::query()
        .filter(ExternalPackageAttempt::user_id.eq(fixture.learner.id))
        .first_or_fail()
        .await?;
    assert_eq!(attempt.completion_status, "passed");

    Ok(())
}

#[laravel::test]
async fn relaunching_after_finishing_restores_passed_status_and_suspend_data(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let package = upload(&app, &fixture).await?;

    let first = launch(&app, &fixture, &package).await;
    let first_commit = first["commit_url"].as_str().unwrap().to_string();

    app.post(&first_commit)
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 1,
            "finish": false,
            "cmi": {
                "cmi.core.lesson_status": "incomplete",
                "cmi.core.lesson_location": "page-1",
                "cmi.core.score.raw": "",
                "cmi.core.score.min": "0",
                "cmi.core.score.max": "100",
                "cmi.core.session_time": "0000:00:00",
                "cmi.core.exit": "",
                "cmi.suspend_data": "1",
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "saved": true }));

    app.post(&first_commit)
        .acting_as(&fixture.learner)
        .json(json!({
            "sequence": 2,
            "finish": true,
            "cmi": {
                "cmi.core.lesson_status": "passed",
                "cmi.core.lesson_location": "page-1",
                "cmi.core.score.raw": "90",
                "cmi.core.score.min": "0",
                "cmi.core.score.max": "100",
                "cmi.core.session_time": "00:05:00",
                "cmi.core.exit": "",
                "cmi.suspend_data": "1",
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "saved": true }));

    app.get(format!("/learn/{}/packages/{}", fixture.course.slug, package.id))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("scorm/Player")
        .equals("attempt.completion_status", "passed")
        .equals("attempt.score_raw", 90.0)
        .equals("attempt.total_time_seconds", 300);

    let second = launch(&app, &fixture, &package).await;
    let second_token = second["token"].as_str().unwrap().to_string();

    app.get(format!("/scorm/content/{second_token}/index.html"))
        .await
        .assert_ok()
        .assert_see("\"cmi.core.lesson_status\":\"passed\"")
        .assert_see("\"cmi.suspend_data\":\"1\"")
        .assert_see("\"cmi.core.score.raw\":\"90\"")
        .assert_see("\"cmi.core.entry\":\"resume\"")
        .assert_see("\"cmi.core.total_time\":\"0000:05:00\"");

    Ok(())
}
