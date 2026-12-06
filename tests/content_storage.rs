use app::models::{Course, CourseSection, Enrollment, Lesson, LessonResource, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

struct Fixture {
    owner: User,
    course: Course,
    lesson: Lesson,
}

async fn fixture() -> laravel::Result<Fixture> {
    let owner = User::factory().instructor().create().await?;
    let course = create!(Course::factory().published() { instructor: &owner }).await?;
    let section = create!(CourseSection::factory() { course: &course, visible: true }).await?;
    let lesson = create!(Lesson::factory() { section: &section, visible: true }).await?;

    Ok(Fixture { owner, course, lesson })
}

fn fake_mp4() -> Vec<u8> {
    let mut bytes = b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom".to_vec();
    bytes.extend_from_slice(&[0u8; 64]);
    bytes
}

fn object_storage() -> Application {
    app::testing::configure()
        .with_envs([
            ("FILESYSTEM_DISK", "s3"),
            ("AWS_BUCKET", "athenemy-test"),
            ("AWS_DEFAULT_REGION", "us-east-1"),
            ("AWS_ACCESS_KEY_ID", "test-key"),
            ("AWS_SECRET_ACCESS_KEY", "test-secret"),
            ("AWS_ENDPOINT", "http://127.0.0.1:59999"),
            ("AWS_USE_PATH_STYLE_ENDPOINT", "true"),
        ])
        .create()
}

#[laravel::test]
async fn uploaded_videos_are_private_and_served_only_to_people_who_may_watch(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let public = storage::fake("public")?;
    let fixture = fixture().await?;
    let base = format!(
        "/dashboard/courses/{}/lessons/{}",
        fixture.course.slug, fixture.lesson.id
    );

    app.post(format!("{base}/video"))
        .acting_as(&fixture.owner)
        .attach("video", Attachment::from_data(fake_mp4(), "intro.mp4"))
        .await
        .assert_redirect();

    let lesson = Lesson::find_or_fail(fixture.lesson.id).await?;
    let key = lesson.video_asset_key.clone().expect("stored key");
    assert!(key.starts_with(&format!("courses/{}/videos/", fixture.course.id)));
    assert_eq!(lesson.video_url, None, "uploads must not expose a public URL");
    disk.assert_exists(&key).await;
    public.assert_missing(&key).await;

    let video = format!("/learn/{}/lessons/{}/video", fixture.course.slug, lesson.id);
    let stranger = User::factory().create().await?;
    app.get(&video).await.assert_not_found();
    app.get(&video).acting_as(&stranger).await.assert_not_found();

    let learner = User::factory().create().await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: fixture.course.id
    })
    .await?;
    app.get(&video)
        .acting_as(&learner)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "video/mp4");
    app.get(&video).acting_as(&fixture.owner).await.assert_ok();

    app.get(format!("/learn/{}/lessons/{}", fixture.course.slug, lesson.id))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .equals("lesson.video.kind", "video")
        .satisfies("lesson.video.src", |src: String| src.ends_with(&video));

    Ok(())
}

#[laravel::test]
async fn resource_files_download_through_an_authorized_route(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let fixture = fixture().await?;

    app.post(format!(
        "/dashboard/courses/{}/lessons/{}/resources",
        fixture.course.slug, fixture.lesson.id
    ))
    .acting_as(&fixture.owner)
    .form([("title", "Workbook")])
    .attach(
        "file",
        Attachment::from_data(b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n".to_vec(), "w.pdf"),
    )
    .await
    .assert_redirect();

    let resource = LessonResource::first_where(LessonResource::title.eq("Workbook"))
        .await?
        .expect("resource");
    disk.assert_exists(resource.file_key.as_deref().unwrap()).await;
    let path = format!(
        "/learn/{}/lessons/{}/resources/{}",
        fixture.course.slug, fixture.lesson.id, resource.id
    );
    assert!(resource.file_url.ends_with(&path), "{}", resource.file_url);

    let learner = User::factory().create().await?;
    app.get(&path).acting_as(&learner).await.assert_not_found();
    create!(Enrollment {
        user_id: learner.id,
        course_id: fixture.course.id
    })
    .await?;
    app.get(&path)
        .acting_as(&learner)
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "attachment")
        .assert_header_contains("content-disposition", "workbook.pdf");

    let other = create!(Course::factory().published() { instructor: &fixture.owner }).await?;
    app.get(format!(
        "/learn/{}/lessons/{}/resources/{}",
        other.slug, fixture.lesson.id, resource.id
    ))
    .acting_as(&fixture.owner)
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn direct_uploads_are_only_offered_for_object_storage(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.post(format!(
        "/dashboard/courses/{}/lessons/{}/video/uploads",
        fixture.course.slug, fixture.lesson.id
    ))
    .acting_as(&fixture.owner)
    .json(json!({ "content_type": "video/mp4", "size": 1024 }))
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test(app = object_storage)]
async fn object_storage_signs_direct_video_uploads(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let uploads = format!(
        "/dashboard/courses/{}/lessons/{}/video/uploads",
        fixture.course.slug, fixture.lesson.id
    );

    let outsider = User::factory().instructor().create().await?;
    app.post(&uploads)
        .acting_as(&outsider)
        .json(json!({ "content_type": "video/mp4", "size": 1024 }))
        .await
        .assert_not_found();
    app.post(&uploads)
        .acting_as(&fixture.owner)
        .json(json!({ "content_type": "text/html", "size": 1024 }))
        .await
        .assert_invalid(&["content_type"]);
    app.post(&uploads)
        .acting_as(&fixture.owner)
        .json(json!({ "content_type": "video/mp4", "size": 6u64 * 1024 * 1024 * 1024 }))
        .await
        .assert_invalid(&["size"]);

    let signed = app
        .post(&uploads)
        .acting_as(&fixture.owner)
        .json(json!({ "content_type": "video/mp4", "size": 1024 }))
        .await
        .assert_ok()
        .json();
    let url = signed["url"].as_str().unwrap();
    assert_eq!(signed["method"], "PUT");
    assert!(
        url.starts_with("http://127.0.0.1:59999/athenemy-test/courses/"),
        "{url}"
    );
    assert!(url.contains("X-Amz-Signature="), "{url}");

    let token = signed["token"].as_str().unwrap();
    let other_lesson = create!(Lesson::factory() { section_id: fixture.lesson.section_id }).await?;
    app.post(format!(
        "/dashboard/courses/{}/lessons/{}/video",
        fixture.course.slug, other_lesson.id
    ))
    .acting_as(&fixture.owner)
    .form([("upload_token", token)])
    .await
    .assert_invalid(&["video"]);
    app.post(format!(
        "/dashboard/courses/{}/lessons/{}/video",
        fixture.course.slug, fixture.lesson.id
    ))
    .acting_as(&fixture.owner)
    .form([("upload_token", "forged")])
    .await
    .assert_invalid(&["video"]);

    Ok(())
}

#[laravel::test]
async fn assignment_files_are_stored_on_the_private_disk(_app: Application) -> laravel::Result<()> {
    assert_eq!(app::support::storage::private(), "local");

    Ok(())
}

#[laravel::test(app = object_storage)]
async fn object_storage_keeps_private_files_off_the_public_disk(_app: Application) -> laravel::Result<()> {
    assert_eq!(app::support::storage::private(), "s3");
    assert!(app::support::storage::is_object_storage("course_media"));
    assert!(app::support::storage::is_object_storage("scorm"));
    assert!(!app::support::storage::is_object_storage("public"));

    Ok(())
}
