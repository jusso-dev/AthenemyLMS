use app::actions::enrollments;
use app::models::{
    Aggregation, Assessment, AssessmentAttempt, AssessmentSubmission, Course, GradeCategory, GradeOutcome, GradeScale,
    LearningEvent, OutcomeRating, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

struct Book {
    teacher: User,
    learner: User,
    course: Course,
    assignment: Assessment,
}

async fn book() -> laravel::Result<Book> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = Course::factory()
        .published()
        .for_(Course::instructor, &teacher)
        .create()
        .await?;
    enrollments::enroll(&learner, &course, "self").await?;
    let assignment = Assessment::factory()
        .assignment()
        .for_(Assessment::course, &course)
        .state(|assessment, _| assessment.title("Portfolio").passing_score(50))
        .create()
        .await?;

    Ok(Book {
        teacher,
        learner,
        course,
        assignment,
    })
}

fn manage(book: &Book, path: &str) -> String {
    format!("/dashboard/courses/{}{path}", book.course.slug)
}

async fn submit(app: &Application, book: &Book) -> laravel::Result<AssessmentSubmission> {
    let learn = format!("/learn/{}/assessments/{}", book.course.slug, book.assignment.id);
    app.post(format!("{learn}/attempts"))
        .acting_as(&book.learner)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::user_id.eq(book.learner.id) & AssessmentAttempt::submitted_at.is_null())
        .first_or_fail()
        .await?;
    app.post(format!("{learn}/attempts/{}/submission", attempt.id))
        .acting_as(&book.learner)
        .form([("response_text", "My portfolio")])
        .await
        .assert_redirect();
    AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await
}

async fn scale(app: &Application, book: &Book) -> laravel::Result<GradeScale> {
    app.post(manage(book, "/grade-scales"))
        .acting_as(&book.teacher)
        .json(json!({ "name": "Competency", "items": ["Not yet", "Achieved", "Excellent"] }))
        .await
        .assert_redirect();
    GradeScale::query()
        .filter(GradeScale::course_id.eq(book.course.id))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn scale_graded_assignments_show_labels_in_the_gradebook(app: Application) -> laravel::Result<()> {
    let mut book = book().await?;
    let scale = scale(&app, &book).await?;
    app.post(manage(&book, "/grade-scales"))
        .acting_as(&book.teacher)
        .json(json!({ "name": "Too short", "items": ["only"] }))
        .await
        .assert_invalid(&["items"]);
    update!(book.assignment { scale_id: scale.id }).await?;

    let submission = submit(&app, &book).await?;
    let grading = manage(&book, &format!("/grading/{}", submission.id));
    app.put(&grading)
        .acting_as(&book.teacher)
        .json(json!({ "score": 50 }))
        .await
        .assert_invalid(&["scale_value"]);
    app.put(&grading)
        .acting_as(&book.teacher)
        .json(json!({ "scale_value": 1 }))
        .await
        .assert_redirect();

    let graded = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!((graded.scale_value, graded.score), (Some(1), 50));

    app.get(manage(&book, "/gradebook"))
        .acting_as(&book.teacher)
        .await
        .assert_inertia()
        .equals("rows.data.0.cells.0.scale_label", "Achieved")
        .equals("columns.0.scale", json!(["Not yet", "Achieved", "Excellent"]));
    let csv = app
        .get(manage(&book, "/gradebook/export"))
        .acting_as(&book.teacher)
        .await;
    assert!(csv.text().contains("Achieved"));
    app.get(format!("/dashboard/grades/{}", book.course.slug))
        .acting_as(&book.learner)
        .await
        .assert_inertia()
        .equals("items.0.scale_label", "Achieved");

    app.delete(manage(&book, &format!("/grade-scales/{}", scale.id)))
        .acting_as(&book.teacher)
        .await
        .assert_invalid(&["scale"]);

    Ok(())
}

#[laravel::test]
async fn overrides_take_precedence_and_locks_block_regrading(app: Application) -> laravel::Result<()> {
    let book = book().await?;
    let submission = submit(&app, &book).await?;
    let grading = manage(&book, &format!("/grading/{}", submission.id));
    app.put(&grading)
        .acting_as(&book.teacher)
        .json(json!({ "score": 40 }))
        .await
        .assert_redirect();

    app.post(manage(&book, "/grade-overrides"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "assessment_id": book.assignment.id, "score": 88, "locked": true }))
        .await
        .assert_redirect();

    app.get(manage(&book, "/gradebook"))
        .acting_as(&book.teacher)
        .await
        .assert_inertia()
        .equals("rows.data.0.cells.0.score", 88)
        .equals("rows.data.0.cells.0.overridden", true)
        .equals("rows.data.0.cells.0.locked", true)
        .equals("rows.data.0.overall", 88);
    app.get(format!("/dashboard/grades/{}", book.course.slug))
        .acting_as(&book.learner)
        .await
        .assert_inertia()
        .equals("items.0.score", 88);

    app.put(&grading)
        .acting_as(&book.teacher)
        .json(json!({ "score": 10 }))
        .await
        .assert_invalid(&["score"]);
    assert_eq!(AssessmentSubmission::find_or_fail(submission.id).await?.score, 40);

    let event = LearningEvent::query()
        .filter(LearningEvent::kind.eq("grade.overridden"))
        .first_or_fail()
        .await?;
    assert_eq!(event.payload["score"], json!(88));
    assert_eq!(event.payload["old_score"], Value::Null);

    // A course-total override beats the computed total; clearing falls back.
    app.post(manage(&book, "/grade-overrides"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "score": 95 }))
        .await
        .assert_redirect();
    app.get(manage(&book, "/gradebook"))
        .acting_as(&book.teacher)
        .await
        .assert_inertia()
        .equals("rows.data.0.overall", 95)
        .equals("rows.data.0.overall_overridden", true);
    app.post(manage(&book, "/grade-overrides"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "clear": true }))
        .await
        .assert_redirect();

    let history = app
        .get(manage(&book, "/gradebook/history"))
        .acting_as(&book.teacher)
        .await;
    history.assert_inertia().component("assessments/GradeHistory");
    let actions: Vec<String> = history
        .assert_inertia()
        .prop("history")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| row["action"].as_str().map(str::to_owned))
        .collect();
    for expected in ["graded", "overridden", "override_cleared"] {
        assert!(
            actions.iter().any(|action| action == expected),
            "missing {expected} in {actions:?}"
        );
    }

    let outsider = User::factory().create().await?;
    app.post(manage(&book, "/grade-overrides"))
        .acting_as(&outsider)
        .json(json!({ "user_id": book.learner.id, "score": 1 }))
        .await
        .assert_not_found();
    let stranger = User::factory().create().await?;
    app.post(manage(&book, "/grade-overrides"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": stranger.id, "score": 1 }))
        .await
        .assert_invalid(&["user_id"]);

    Ok(())
}

#[laravel::test]
async fn grades_stay_hidden_until_their_date(app: Application) -> laravel::Result<()> {
    let mut book = book().await?;
    app.freeze_second();
    update!(book.assignment { grades_hidden_until: laravel::now().timestamp() + 48.hours() }).await?;
    let submission = submit(&app, &book).await?;
    app.put(manage(&book, &format!("/grading/{}", submission.id)))
        .acting_as(&book.teacher)
        .json(json!({ "score": 77, "feedback": "Secret until Friday" }))
        .await
        .assert_redirect();

    let result = format!(
        "/learn/{}/assessments/{}/results/{}",
        book.course.slug, book.assignment.id, submission.id
    );
    let hidden = app.get(&result).acting_as(&book.learner).await;
    hidden.assert_inertia().equals("submission.summary.score", Value::Null);
    assert!(!hidden.text().contains("Secret until Friday"));
    app.get(format!("/dashboard/grades/{}", book.course.slug))
        .acting_as(&book.learner)
        .await
        .assert_inertia()
        .equals("items.0.score", Value::Null);

    app.travel(49.hours());
    app.get(&result)
        .acting_as(&book.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", 77)
        .equals("submission.feedback", "Secret until Friday");

    Ok(())
}

#[laravel::test]
async fn category_aggregation_changes_the_course_total(app: Application) -> laravel::Result<()> {
    let book = book().await?;
    let category = create!(GradeCategory {
        course_id: book.course.id,
        name: "Projects",
        weight: 100,
    })
    .await?;
    let mut first = book.assignment.clone();
    update!(first {
        grade_category_id: category.id,
        grade_weight: 1
    })
    .await?;
    let mut second = Assessment::factory()
        .assignment()
        .for_(Assessment::course, &book.course)
        .create()
        .await?;
    update!(second {
        grade_category_id: category.id,
        grade_weight: 3,
        title: "Capstone"
    })
    .await?;

    let submission = submit(&app, &book).await?;
    app.put(manage(&book, &format!("/grading/{}", submission.id)))
        .acting_as(&book.teacher)
        .json(json!({ "score": 100 }))
        .await
        .assert_redirect();

    assert_eq!(total(&app, &book, &category, Aggregation::Mean).await?, json!(50));
    assert_eq!(
        total(&app, &book, &category, Aggregation::WeightedMean).await?,
        json!(25)
    );
    assert_eq!(
        total(&app, &book, &category, Aggregation::SimpleWeightedMean).await?,
        json!(100)
    );

    app.put(manage(&book, &format!("/grade-categories/{}", category.id)))
        .acting_as(&book.teacher)
        .json(json!({ "name": "Projects", "weight": 100, "aggregation": "natural" }))
        .await
        .assert_redirect();
    assert_eq!(
        GradeCategory::find_or_fail(category.id).await?.aggregation,
        Aggregation::Natural
    );

    Ok(())
}

async fn total(
    app: &Application,
    book: &Book,
    category: &GradeCategory,
    aggregation: Aggregation,
) -> laravel::Result<Value> {
    let mut category = category.clone();
    update!(category { aggregation }).await?;
    let page = app.get(manage(book, "/gradebook")).acting_as(&book.teacher).await;
    Ok(page
        .assert_inertia()
        .prop("rows.data.0.overall")
        .cloned()
        .unwrap_or(Value::Null))
}

#[laravel::test]
async fn outcomes_are_linked_and_rated(app: Application) -> laravel::Result<()> {
    let book = book().await?;
    let scale = scale(&app, &book).await?;
    app.post(manage(&book, "/grade-outcomes"))
        .acting_as(&book.teacher)
        .json(json!({ "short_name": "COMM", "full_name": "Communicates clearly", "scale_id": scale.id }))
        .await
        .assert_redirect();
    let outcome = GradeOutcome::query()
        .filter(GradeOutcome::course_id.eq(book.course.id))
        .first_or_fail()
        .await?;
    let base = manage(&book, &format!("/assessments/{}", book.assignment.id));

    app.post(format!("{base}/outcome-ratings"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "outcome_id": outcome.id, "scale_value": 2 }))
        .await
        .assert_invalid(&["outcome_id"]);
    app.put(format!("{base}/outcomes"))
        .acting_as(&book.teacher)
        .json(json!({ "outcome_ids": [outcome.id] }))
        .await
        .assert_redirect();
    app.post(format!("{base}/outcome-ratings"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "outcome_id": outcome.id, "scale_value": 7 }))
        .await
        .assert_invalid(&["scale_value"]);
    app.post(format!("{base}/outcome-ratings"))
        .acting_as(&book.teacher)
        .json(json!({ "user_id": book.learner.id, "outcome_id": outcome.id, "scale_value": 2 }))
        .await
        .assert_redirect();
    assert_eq!(
        OutcomeRating::query()
            .filter(OutcomeRating::user_id.eq(book.learner.id))
            .first_or_fail()
            .await?
            .scale_value,
        2
    );

    Ok(())
}

#[laravel::test]
async fn exports_xlsx_and_imports_csv_grades(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let book = book().await?;

    let xlsx = app
        .get(manage(&book, "/gradebook/export.xlsx"))
        .acting_as(&book.teacher)
        .await;
    xlsx.assert_ok()
        .assert_header_contains("content-type", "spreadsheetml")
        .assert_download(&format!("{}-gradebook.xlsx", book.course.slug));
    assert!(xlsx.text().starts_with("PK"), "an xlsx is a zip archive");
    app.get(manage(&book, "/gradebook/export.xlsx"))
        .acting_as(&book.learner)
        .await
        .assert_not_found();

    let csv = format!(
        "Learner,Email,Portfolio\r\n\"{}\",{},72\r\nGhost,nobody@example.test,50\r\n",
        book.learner.name, book.learner.email
    );
    app.post(manage(&book, "/gradebook/import"))
        .acting_as(&book.teacher)
        .attach("file", Attachment::from_data(csv.into_bytes(), "grades.csv"))
        .await
        .assert_redirect();
    app.get(manage(&book, "/gradebook"))
        .acting_as(&book.teacher)
        .await
        .assert_inertia()
        .equals("rows.data.0.cells.0.score", 72)
        .equals("rows.data.0.cells.0.overridden", true);

    app.post(manage(&book, "/gradebook/import"))
        .acting_as(&book.teacher)
        .attach(
            "file",
            Attachment::from_data(b"Name,Score\r\nx,1\r\n".to_vec(), "grades.csv"),
        )
        .await
        .assert_invalid(&["file"]);

    app.get(manage(&book, &format!("/gradebook/learners/{}", book.learner.id)))
        .acting_as(&book.teacher)
        .await
        .assert_inertia()
        .component("assessments/UserReport")
        .equals("row.cells.0.score", 72);

    Ok(())
}
