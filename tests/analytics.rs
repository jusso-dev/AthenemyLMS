use app::models::{
    Course, CourseSection, Enrollment, EnrollmentStatus, Lesson, LessonProgress, Organization, OrganizationMembership,
    OrganizationRole, Payment, PaymentStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Dates;
use serde_json::Value;

struct Fixture {
    teacher: User,
    course: Course,
    lessons: Vec<Lesson>,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let course = create!(Course::factory() { instructor: &teacher, title: "Rust Foundations" }).await?;
    let section = create!(CourseSection::factory() { course: &course }).await?;
    let mut lessons = Vec::new();
    for position in 0..4 {
        lessons.push(create!(Lesson::factory() { section: &section, position }).await?);
    }

    Ok(Fixture {
        teacher,
        course,
        lessons,
    })
}

async fn learner(course: &Course, status: EnrollmentStatus, completed: &[&Lesson]) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id,
        status,
        last_accessed_at: laravel::now(),
    })
    .await?;

    for lesson in completed {
        create!(LessonProgress {
            user_id: user.id,
            lesson_id: lesson.id,
            completed_at: laravel::now()
        })
        .await?;
    }

    Ok(user)
}

async fn payment(
    user: &User,
    course: &Course,
    amount: i32,
    refunded: i32,
    currency: &str,
    status: PaymentStatus,
) -> laravel::Result<()> {
    create!(Payment {
        user_id: user.id,
        course_id: course.id,
        amount_cents: amount,
        refunded_amount_cents: refunded,
        currency,
        status,
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn analytics_requires_a_teacher(app: Application) -> laravel::Result<()> {
    let student = User::factory().create().await?;

    app.get("/dashboard/analytics").await.assert_redirect_to("/login");
    app.get("/dashboard/analytics")
        .acting_as(&student)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn totals_and_revenue_net_out_refunds(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let all: Vec<&Lesson> = fixture.lessons.iter().collect();
    let half: Vec<&Lesson> = fixture.lessons.iter().take(2).collect();

    let finished = learner(&fixture.course, EnrollmentStatus::Completed, &all).await?;
    let halfway = learner(&fixture.course, EnrollmentStatus::Active, &half).await?;
    learner(&fixture.course, EnrollmentStatus::Cancelled, &[]).await?;

    payment(&finished, &fixture.course, 10_000, 0, "usd", PaymentStatus::Paid).await?;
    payment(
        &halfway,
        &fixture.course,
        10_000,
        2_500,
        "usd",
        PaymentStatus::PartiallyRefunded,
    )
    .await?;
    payment(&halfway, &fixture.course, 5_000, 5_000, "USD", PaymentStatus::Refunded).await?;
    payment(&halfway, &fixture.course, 8_000, 0, "eur", PaymentStatus::Paid).await?;
    payment(&halfway, &fixture.course, 9_999, 0, "usd", PaymentStatus::Pending).await?;

    let other_teacher_course = Course::factory().create().await?;
    let stranger = User::factory().create().await?;
    payment(&stranger, &other_teacher_course, 99_999, 0, "usd", PaymentStatus::Paid).await?;

    app.get("/dashboard/analytics")
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("analytics/Overview")
        .equals("totals.learners", 2)
        .equals("totals.enrollments", 2)
        .equals("totals.completions", 1)
        .equals("totals.completion_rate", 50.0)
        .equals("totals.avg_progress", 75.0)
        .equals("totals.active_7d", 2)
        .equals(
            "revenue",
            json!([
                { "currency": "eur", "net_cents": 8_000 },
                { "currency": "usd", "net_cents": 17_500 },
            ]),
        )
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Rust Foundations");

    Ok(())
}

#[laravel::test]
async fn organisation_instructors_see_org_courses_and_courses_sort_safely(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let organization = Organization::factory().create().await?;
    let colleague = User::factory().instructor().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: colleague.id,
        role: OrganizationRole::Instructor,
    })
    .await?;
    let org_course = create!(Course::factory() { title: "Alpha Org Course", organization_id: organization.id }).await?;
    learner(&org_course, EnrollmentStatus::Active, &[]).await?;
    learner(&org_course, EnrollmentStatus::Active, &[]).await?;

    app.get("/dashboard/analytics?sort=title&direction=asc")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Alpha Org Course");

    let admin = User::factory().admin().create().await?;
    app.get("/dashboard/analytics?sort=title&direction=asc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("courses.data", |courses: Vec<Value>| {
            let titles: Vec<&str> = courses.iter().filter_map(|course| course["title"].as_str()).collect();
            titles
                .windows(2)
                .all(|pair| pair[0].to_lowercase() <= pair[1].to_lowercase())
        });

    app.get("/dashboard/analytics?sort=learners&direction=desc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("courses.data.0.title", "Alpha Org Course");

    app.get("/dashboard/analytics?sort=id;DROP%20TABLE%20courses&direction=sideways")
        .acting_as(&fixture.teacher)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("sort", "learners")
        .equals("direction", "desc");

    Ok(())
}

#[laravel::test]
async fn the_timeline_buckets_enrolments(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    learner(&fixture.course, EnrollmentStatus::Active, &[]).await?;
    learner(&fixture.course, EnrollmentStatus::Active, &[]).await?;

    app.get("/dashboard/analytics?period=day")
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("timeline", 30)
        .satisfies("timeline", |periods: Vec<Value>| {
            periods
                .iter()
                .map(|period| period["enrollments"].as_i64().unwrap_or(0))
                .sum::<i64>()
                == 2
        });

    Ok(())
}

#[laravel::test]
async fn course_reports_are_limited_to_managers(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let other_teacher = User::factory().instructor().create().await?;
    let student = learner(&fixture.course, EnrollmentStatus::Active, &[]).await?;
    let url = format!("/dashboard/courses/{}/reports", fixture.course.slug);

    app.get(&url).await.assert_redirect_to("/login");
    app.get(&url).acting_as(&other_teacher).await.assert_not_found();
    app.get(&url).acting_as(&student).await.assert_not_found();
    app.get(format!("{url}/export"))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn course_reports_show_progress_matrix_and_risk(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let first_two: Vec<&Lesson> = fixture.lessons.iter().take(2).collect();
    let engaged = learner(&fixture.course, EnrollmentStatus::Active, &first_two).await?;

    let quiet = User::factory().create().await?;
    create!(Enrollment {
        user_id: quiet.id,
        course_id: fixture.course.id,
        last_accessed_at: laravel::now().minus(20.days()),
        created_at: laravel::now().minus(30.days()),
    })
    .await?;

    let overdue = User::factory().create().await?;
    create!(Enrollment {
        user_id: overdue.id,
        course_id: fixture.course.id,
        last_accessed_at: laravel::now(),
        due_at: laravel::now().minus(1.day()),
    })
    .await?;

    let page = app
        .get(format!("/dashboard/courses/{}/reports", fixture.course.slug))
        .acting_as(&fixture.teacher)
        .await;
    let inertia = page.assert_inertia();
    inertia
        .component("analytics/CourseReport")
        .has_count("lessons", 4)
        .has_count("learners.data", 3)
        .has_count("at_risk", 2);

    let learners = inertia.prop("learners.data").cloned().unwrap();
    let row = |user: &User| {
        learners
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["user_id"] == user.id)
            .cloned()
            .unwrap()
    };

    assert_eq!(row(&engaged)["progress"], 50);
    assert_eq!(row(&engaged)["risk"], "on_track");
    assert_eq!(
        row(&engaged)["completed_lessons"],
        json!([fixture.lessons[0].id, fixture.lessons[1].id])
    );
    assert_eq!(row(&quiet)["risk"], "inactive");
    assert_eq!(row(&overdue)["risk"], "overdue");

    Ok(())
}

#[laravel::test]
async fn course_reports_export_csv_safely(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let mischief = create!(User::factory() { name: "=HYPERLINK(\"https://evil.test\")" }).await?;
    create!(Enrollment {
        user_id: mischief.id,
        course_id: fixture.course.id
    })
    .await?;
    let first: Vec<&Lesson> = fixture.lessons.iter().take(1).collect();
    let regular = learner(&fixture.course, EnrollmentStatus::Active, &first).await?;

    let response = app
        .get(format!("/dashboard/courses/{}/reports/export", fixture.course.slug))
        .acting_as(&fixture.teacher)
        .await;

    response
        .assert_ok()
        .assert_download(&format!("{}-report.csv", fixture.course.slug))
        .assert_header_contains("content-type", "text/csv");

    let body = response.text();
    assert!(body.starts_with("Learner,Email,Status,Progress %"));
    assert!(body.contains("\"'=HYPERLINK(\"\"https://evil.test\"\")\""));
    assert!(body.contains(&format!("{},{},active,25,1/4", regular.name, regular.email)));

    Ok(())
}

#[laravel::test]
async fn at_risk_learners_page_and_the_csv_streams_everyone(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    for _ in 0..30 {
        let user = learner(&fixture.course, EnrollmentStatus::Active, &[]).await?;
        laravel::model::update!(Enrollment::query().filter(Enrollment::user_id.eq(user.id)) {
            due_at: laravel::now().minus(1.days()),
        })
        .await?;
    }
    let report = format!("/dashboard/courses/{}/reports", fixture.course.slug);

    let page = app.get(format!("{report}?risk=1")).acting_as(&fixture.teacher).await;
    let page = page.assert_inertia();
    page.equals("risk_only", true)
        .has_count("learners.data", 25)
        .has_count("at_risk", 10);
    let total = page.prop("at_risk_total").and_then(Value::as_i64).unwrap();
    assert_eq!(total, 30);
    page.equals("learners.total", total);

    let csv = app
        .get(format!("{report}/export"))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok()
        .text();
    assert_eq!(csv.lines().count(), 31);
    assert!(csv.starts_with("Learner,Email,"));

    Ok(())
}
