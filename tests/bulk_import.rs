use app::jobs::platform_admin::RunBulkImport;
use app::models::{
    BulkImport, Cohort, CohortMembership, Course, Enrollment, EnrollmentStatus, Organization, OrganizationMembership,
    OrganizationRole, User,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{queue, storage};

fn csv(contents: &str) -> Attachment {
    Attachment::from_data(contents.as_bytes().to_vec(), "import.csv")
}

#[laravel::test]
async fn only_admins_and_importers_reach_imports(app: Application) -> laravel::Result<()> {
    let student = User::factory().create().await?;

    app.get("/dashboard/admin/imports").await.assert_redirect_to("/login");
    app.get("/dashboard/admin/imports")
        .acting_as(&student)
        .await
        .assert_forbidden();
    app.post("/dashboard/admin/imports")
        .acting_as(&student)
        .form([("kind", "users")])
        .attach("file", csv("email,name\nx@example.com,X\n"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_user_csv_previews_row_errors_then_commits(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let organization = Organization::factory().create().await?;
    let course = create!(Course::factory().published() { short_name: "LDF101" }).await?;
    create!(User::factory() { email: "existing@example.com", name: "Old Name" }).await?;

    let file = format!(
        "email,name,role,course,course_role,organization,org_role,cohort,locale\n\
         new@example.com,New Person,student,LDF101,student,{slug},member,Spring,es\n\
         existing@example.com,Renamed,,LDF101,teacher,,,,\n\
         not-an-email,Bad,,,,,,,\n\
         ghost@example.com,Ghost,,NOPE,,,,,\n\
         new@example.com,Dup,,,,,,,\n",
        slug = organization.slug
    );

    let preview = app
        .post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "users")])
        .attach("file", csv(&file))
        .await;
    let page = preview.assert_inertia();
    page.component("bulk/Preview")
        .equals("preview.total", 5)
        .equals("preview.creates", 1)
        .equals("preview.updates", 1)
        .has_count("preview.errors", 3)
        .equals("preview.errors.0.row", 4);
    assert!(
        User::query()
            .filter(User::email.eq("new@example.com"))
            .first()
            .await?
            .is_none(),
        "dry run writes nothing"
    );

    let import = BulkImport::query().first().await?.unwrap();
    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/dashboard/admin/imports/{}", import.id));

    let created = User::query()
        .filter(User::email.eq("new@example.com"))
        .first()
        .await?
        .unwrap();
    assert_eq!(created.locale.as_deref(), Some("es"));
    assert!(Enrollment::has_access(created.id, course.id).await?);
    let membership = OrganizationMembership::find_for(organization.id, created.id)
        .await?
        .unwrap();
    assert_eq!(membership.role, OrganizationRole::Member);
    let cohort = Cohort::query()
        .filter(Cohort::course_id.eq(course.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(cohort.name, "Spring");
    assert!(
        CohortMembership::query()
            .filter(CohortMembership::user_id.eq(created.id))
            .exists()
            .await?
    );

    let existing = User::query()
        .filter(User::email.eq("existing@example.com"))
        .first()
        .await?
        .unwrap();
    assert_eq!(existing.name, "Renamed");
    assert_eq!(
        Enrollment::find_for(existing.id, course.id).await?.unwrap().role,
        "teacher"
    );

    let import = BulkImport::find_or_fail(import.id).await?;
    assert_eq!(import.status, "completed");
    assert_eq!(
        (import.created_count, import.updated_count, import.error_count),
        (1, 1, 3)
    );

    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn unknown_columns_are_rejected_before_preview(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;

    app.post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "users")])
        .attach("file", csv("email,shoe_size\na@example.com,9\n"))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn organisation_admins_import_only_into_their_organisation(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let other = Organization::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: owner.id,
        role: OrganizationRole::Owner
    })
    .await?;
    create!(Course::factory() { short_name: "ORG1", organization_id: organization.id }).await?;
    create!(Course::factory() { short_name: "OTHER1", organization_id: other.id }).await?;

    app.post("/dashboard/admin/imports")
        .acting_as(&owner)
        .form([("kind", "users"), ("organization_id", &other.id.to_string())])
        .attach("file", csv("email,name\na@example.com,A\n"))
        .await
        .assert_not_found();

    app.post("/dashboard/admin/imports")
        .acting_as(&owner)
        .form([("kind", "users"), ("organization_id", &organization.id.to_string())])
        .attach(
            "file",
            csv("email,name,course\na@example.com,A,ORG1\nb@example.com,B,OTHER1\n"),
        )
        .await
        .assert_inertia()
        .equals("preview.creates", 1)
        .has_count("preview.errors", 1);

    Ok(())
}

#[laravel::test]
async fn courses_and_enrolments_import_from_csv(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let learner = create!(User::factory() { email: "learner@example.com" }).await?;

    app.post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "courses")])
        .attach(
            "file",
            csv("short_name,title,status,price_cents\nBIO1,Biology Basics,published,0\nBAD,,,x\n"),
        )
        .await
        .assert_inertia()
        .equals("preview.creates", 1)
        .has_count("preview.errors", 1);
    let import = BulkImport::query().first().await?.unwrap();
    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let course = Course::query()
        .filter(Course::short_name.eq("BIO1"))
        .first()
        .await?
        .unwrap();
    assert!(course.is_published());

    app.post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "enrollments")])
        .attach("file", csv("email,course,role\nlearner@example.com,BIO1,student\n"))
        .await
        .assert_inertia()
        .equals("preview.creates", 1);
    let import = BulkImport::query()
        .order_by(BulkImport::id.desc())
        .first()
        .await?
        .unwrap();
    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Enrollment::has_access(learner.id, course.id).await?);

    app.post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "enrollments")])
        .attach("file", csv("email,course,action\nlearner@example.com,BIO1,unenrol\n"))
        .await
        .assert_inertia();
    let import = BulkImport::query()
        .order_by(BulkImport::id.desc())
        .first()
        .await?
        .unwrap();
    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(
        Enrollment::find_for(learner.id, course.id).await?.unwrap().status,
        EnrollmentStatus::Cancelled
    );

    Ok(())
}

#[laravel::test]
async fn large_imports_run_on_the_queue_with_progress(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let queue = queue::fake();
    let admin = User::factory().admin().create().await?;
    let mut file = String::from("email,name\n");
    for index in 0..250 {
        file.push_str(&format!("bulk{index}@example.com,Bulk {index}\n"));
    }

    app.post("/dashboard/admin/imports")
        .acting_as(&admin)
        .form([("kind", "users")])
        .attach("file", csv(&file))
        .await
        .assert_inertia()
        .equals("preview.creates", 250);
    let import = BulkImport::query().first().await?.unwrap();
    app.put(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    queue.assert_pushed_where::<RunBulkImport>(|job| job.import_id == import.id);
    assert_eq!(BulkImport::find_or_fail(import.id).await?.status, "queued");

    app.job(RunBulkImport { import_id: import.id }).await.assert_succeeded();
    let import = BulkImport::find_or_fail(import.id).await?;
    assert_eq!(
        (import.status.as_str(), import.processed_rows, import.created_count),
        ("completed", 250, 250)
    );

    app.get(format!("/dashboard/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("bulk/Show")
        .equals("import.processed_rows", 250);

    Ok(())
}
