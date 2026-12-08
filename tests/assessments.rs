use app::actions::enrollments;
use app::models::{
    Assessment, AssessmentAttempt, AssessmentQuestion, AssessmentSubmission, Course, FeedbackMode, GradingMethod,
    LearningEvent, QuestionType, SubmissionStatus, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

struct Quiz {
    teacher: User,
    learner: User,
    course: Course,
    assessment: Assessment,
    right: AssessmentQuestion,
    other: AssessmentQuestion,
}

/// A published course with an enrolled learner and a two-question multiple-choice quiz.
async fn quiz() -> laravel::Result<Quiz> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = Course::factory()
        .published()
        .for_(Course::instructor, &teacher)
        .create()
        .await?;
    enrollments::enroll(&learner, &course, "self").await?;

    let assessment = Assessment::factory().for_(Assessment::course, &course).create().await?;
    let right = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &assessment)
        .create()
        .await?;
    let other = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &assessment)
        .state(|question, _| question.position(1))
        .create()
        .await?;

    Ok(Quiz {
        teacher,
        learner,
        course,
        assessment,
        right,
        other,
    })
}

fn learn_url(quiz: &Quiz) -> String {
    format!("/learn/{}/assessments/{}", quiz.course.slug, quiz.assessment.id)
}

async fn start(app: &Application, quiz: &Quiz, user: &User) -> laravel::Result<AssessmentAttempt> {
    app.post(format!("{}/attempts", learn_url(quiz)))
        .acting_as(user)
        .await
        .assert_redirect();

    AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(quiz.assessment.id) & AssessmentAttempt::user_id.eq(user.id))
        .order_by(AssessmentAttempt::attempt_number.desc())
        .first_or_fail()
        .await
}

fn answers(quiz: &Quiz, right: i64, other: i64) -> Value {
    json!({ "answers": { quiz.right.id.to_string(): right, quiz.other.id.to_string(): other } })
}

async fn submit(app: &Application, quiz: &Quiz, attempt: &AssessmentAttempt, body: Value) -> TestResponse {
    app.post(format!("{}/attempts/{}/submission", learn_url(quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(body)
        .await
}

async fn submissions_for(quiz: &Quiz) -> laravel::Result<Vec<AssessmentSubmission>> {
    AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(quiz.assessment.id))
        .order_by(AssessmentSubmission::attempt_number.asc())
        .get()
        .await
}

#[laravel::test]
async fn non_enrolled_learners_get_a_404(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let stranger = User::factory().create().await?;

    app.get(learn_url(&quiz)).acting_as(&stranger).await.assert_not_found();
    app.post(format!("{}/attempts", learn_url(&quiz)))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/grades/{}", quiz.course.slug))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(learn_url(&quiz)).await.assert_redirect();

    app.get(learn_url(&quiz))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .component("assessments/Intro");

    Ok(())
}

#[laravel::test]
async fn other_teachers_cannot_manage_or_grade(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let other_teacher = User::factory().instructor().create().await?;
    let base = format!("/dashboard/courses/{}", quiz.course.slug);

    app.get(format!("{base}/assessments"))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();
    app.get(format!("{base}/gradebook"))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();
    app.get(format!("{base}/gradebook/export"))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();
    app.get(format!("{base}/grading"))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();
    app.delete(format!("{base}/assessments/{}", quiz.assessment.id))
        .acting_as(&other_teacher)
        .await
        .assert_not_found();
    app.get(format!("{base}/assessments"))
        .acting_as(&quiz.learner)
        .await
        .assert_not_found();

    app.get(format!("{base}/assessments"))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .component("assessments/Index")
        .has_count("assessments", 1);
    app.assert_model_exists(&quiz.assessment).await;

    Ok(())
}

#[laravel::test]
async fn assessments_from_another_course_are_not_reachable_through_this_one(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let foreign = Assessment::factory().create().await?;

    app.get(format!("/learn/{}/assessments/{}", quiz.course.slug, foreign.id))
        .acting_as(&quiz.learner)
        .await
        .assert_not_found();
    app.get(format!(
        "/dashboard/courses/{}/assessments/{}",
        quiz.course.slug, foreign.id
    ))
    .acting_as(&quiz.teacher)
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn teachers_author_assessments_and_questions(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let base = format!("/dashboard/courses/{}/assessments", quiz.course.slug);

    app.post(&base)
        .acting_as(&quiz.teacher)
        .form([
            ("title", "Unit test"),
            ("type", "quiz"),
            ("passing_score", "60"),
            ("feedback_mode", "after_close"),
            ("grading_method", "average"),
        ])
        .await
        .assert_invalid(&["closes_at"]);

    app.post(&base)
        .acting_as(&quiz.teacher)
        .form([
            ("title", "Unit test"),
            ("type", "quiz"),
            ("passing_score", "60"),
            ("max_attempts", "2"),
            ("time_limit_minutes", "15"),
            ("feedback_mode", "after_passing"),
            ("grading_method", "average"),
            ("required_for_completion", "1"),
            ("closes_at", "2030-01-01T00:00:00Z"),
        ])
        .await
        .assert_redirect();
    let created = Assessment::query()
        .filter(Assessment::title.eq("Unit test"))
        .first_or_fail()
        .await?;
    assert_eq!(created.grading_method, GradingMethod::Average);
    assert_eq!(created.max_attempts, Some(2));
    assert!(created.required_for_completion);
    assert!(created.opens_at.is_none() && created.closes_at.is_some());

    app.put(format!("{base}/{}", created.id))
        .acting_as(&quiz.teacher)
        .form([
            ("title", "Unit test"),
            ("type", "quiz"),
            ("passing_score", "60"),
            ("feedback_mode", "immediate"),
            ("grading_method", "average"),
            ("opens_at", "2030-02-01T00:00:00Z"),
            ("closes_at", "2030-01-01T00:00:00Z"),
        ])
        .await
        .assert_invalid(&["closes_at"]);

    let questions = format!("{base}/{}/questions", created.id);
    app.post(&questions)
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "multiple_choice", "prompt": "Pick", "options": ["Only one"], "correct": [0], "points": 1 }))
        .await
        .assert_invalid(&["options"]);
    app.post(&questions)
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "short_answer", "prompt": "Capital of France?", "accepted_answers": ["Paris", " "], "points": 2 }))
        .await
        .assert_redirect();
    app.post(&questions)
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "multiple_select", "prompt": "Primes", "options": ["2", "4", "5"], "correct": [2, 0, 9], "points": 3 }))
        .await
        .assert_redirect();

    let created_questions = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(created.id))
        .order_by(AssessmentQuestion::position.asc())
        .get()
        .await?;
    assert_eq!(created_questions.len(), 2);
    assert_eq!(created_questions[0].correct_answers, json!(["Paris"]));
    assert_eq!(created_questions[1].kind, QuestionType::MultipleSelect);
    assert_eq!(created_questions[1].correct_answers, json!([0, 2]));

    let ids: Vec<i64> = created_questions.iter().rev().map(|question| question.id).collect();
    app.put(format!("{base}/{}/question-order", created.id))
        .acting_as(&quiz.teacher)
        .json(json!({ "question_ids": ids }))
        .await
        .assert_redirect();
    let first = AssessmentQuestion::find_or_fail(created_questions[1].id).await?;
    assert_eq!(first.position, 0);

    app.get(format!("{base}/{}", created.id))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .component("assessments/Show")
        .has_count("questions", 2)
        .has("questions.0.correct_answers");

    Ok(())
}

#[laravel::test]
async fn question_banks_import_copies_into_an_assessment(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let base = format!("/dashboard/courses/{}", quiz.course.slug);

    app.post(format!("{base}/question-banks"))
        .acting_as(&quiz.teacher)
        .form([("title", "Chapter 1")])
        .await
        .assert_redirect();
    let bank = app::models::QuestionBank::query()
        .filter(app::models::QuestionBank::course_id.eq(quiz.course.id))
        .first_or_fail()
        .await?;
    app.post(format!("{base}/question-banks/{}/questions", bank.id))
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "true_false", "prompt": "Rust is memory safe", "correct": [0], "points": 1 }))
        .await
        .assert_redirect();

    app.post(format!("{base}/assessments/{}/bank-imports", quiz.assessment.id))
        .acting_as(&quiz.teacher)
        .form([("question_bank_id", bank.id.to_string())])
        .await
        .assert_redirect();

    let imported = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(quiz.assessment.id))
        .filter(AssessmentQuestion::kind.eq(QuestionType::TrueFalse))
        .first_or_fail()
        .await?;
    assert_eq!(imported.options, json!(["True", "False"]));
    assert_eq!(imported.position, 2);

    let foreign_bank = create!(app::models::QuestionBank {
        title: "Someone else's"
    })
    .await?;
    app.post(format!("{base}/assessments/{}/bank-imports", quiz.assessment.id))
        .acting_as(&quiz.teacher)
        .form([("question_bank_id", foreign_bank.id.to_string())])
        .await
        .assert_invalid(&["question_bank_id"]);

    Ok(())
}

#[laravel::test]
async fn learners_take_a_quiz_and_see_their_result(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let attempt = start(&app, &quiz, &quiz.learner).await?;

    let take = app
        .get(format!("{}/attempts/{}", learn_url(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .await;
    take.assert_inertia()
        .component("assessments/Take")
        .has_count("questions", 2)
        .missing("questions.0.correct_answers");
    assert!(!take.text().contains("correct_answers"));

    submit(&app, &quiz, &attempt, answers(&quiz, 0, 1))
        .await
        .assert_redirect();

    let submission = submissions_for(&quiz).await?.remove(0);
    assert_eq!(submission.score, 50);
    assert!(!submission.passed);
    assert_eq!(submission.status, SubmissionStatus::Graded);

    app.get(format!("{}/results/{}", learn_url(&quiz), submission.id))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .component("assessments/Result")
        .equals("submission.summary.score", 50)
        .has("review.0.correct_answers");

    let stranger = User::factory().create().await?;
    enrollments::enroll(&stranger, &quiz.course, "self").await?;
    app.get(format!("{}/results/{}", learn_url(&quiz), submission.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn attempt_limits_block_new_attempts(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    update!(quiz.assessment { max_attempts: 2 }).await?;

    for _ in 0..2 {
        let attempt = start(&app, &quiz, &quiz.learner).await?;
        submit(&app, &quiz, &attempt, answers(&quiz, 1, 1))
            .await
            .assert_redirect();
    }

    app.post(format!("{}/attempts", learn_url(&quiz)))
        .acting_as(&quiz.learner)
        .await
        .assert_redirect_to(learn_url(&quiz));
    app.assert_database_count("assessment_attempts", 2).await;

    app.get(learn_url(&quiz))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("attempts_used", 2)
        .equals("blocked", "You have used all of your attempts.");

    Ok(())
}

#[laravel::test]
async fn refreshing_resumes_the_same_attempt_and_deadline(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    update!(quiz.assessment { time_limit_minutes: 10, shuffle_questions: true }).await?;
    app.freeze_second();

    let first = start(&app, &quiz, &quiz.learner).await?;
    app.travel(3.minutes());
    let second = start(&app, &quiz, &quiz.learner).await?;

    assert_eq!(first.id, second.id);
    assert_eq!(second.deadline_at, Some(first.started_at + 10.minutes()));
    assert_eq!(second.question_ids, first.question_ids);
    app.assert_database_count("assessment_attempts", 1).await;

    app.put(format!("{}/attempts/{}", learn_url(&quiz), first.id))
        .acting_as(&quiz.learner)
        .json(json!({ "answers": { quiz.right.id.to_string(): 0, "999999": 1 } }))
        .await
        .assert_ok();

    app.get(format!("{}/attempts/{}", learn_url(&quiz), first.id))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals(&format!("attempt.answers.{}", quiz.right.id), 0)
        .missing("attempt.answers.999999");

    Ok(())
}

#[laravel::test]
async fn expired_attempts_are_consumed_and_graded_from_autosave(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    update!(quiz.assessment { time_limit_minutes: 5, max_attempts: 1 }).await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    app.put(format!("{}/attempts/{}", learn_url(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .json(json!({ "answers": { quiz.right.id.to_string(): 0 } }))
        .await
        .assert_ok();

    app.travel(6.minutes());

    app.put(format!("{}/attempts/{}", learn_url(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .json(json!({ "answers": { quiz.right.id.to_string(): 1 } }))
        .await
        .assert_status(409);

    app.get(learn_url(&quiz))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("blocked", "You have used all of your attempts.")
        .has_count("history", 1);

    let submission = submissions_for(&quiz).await?.remove(0);
    assert_eq!(submission.attempt_id, Some(attempt.id));
    assert_eq!(submission.score, 50);

    submit(&app, &quiz, &attempt, answers(&quiz, 0, 0))
        .await
        .assert_redirect();
    assert_eq!(submissions_for(&quiz).await?.len(), 1);
    assert_eq!(submissions_for(&quiz).await?[0].score, 50);

    Ok(())
}

#[laravel::test]
async fn late_submissions_ignore_forged_answers(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    update!(quiz.assessment { time_limit_minutes: 1 }).await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    app.travel(2.minutes());

    submit(&app, &quiz, &attempt, answers(&quiz, 0, 0))
        .await
        .assert_redirect();

    let submission = submissions_for(&quiz).await?.remove(0);
    assert_eq!(submission.score, 0);
    assert_eq!(submission.answers, json!({}));

    Ok(())
}

#[laravel::test]
async fn double_and_concurrent_submissions_grade_once(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let attempt = start(&app, &quiz, &quiz.learner).await?;

    let first = submit(&app, &quiz, &attempt, answers(&quiz, 0, 0));
    let second = submit(&app, &quiz, &attempt, answers(&quiz, 1, 1));
    let (first, second) = tokio::join!(first, second);
    first.assert_redirect();
    second.assert_redirect();

    let submissions = submissions_for(&quiz).await?;
    assert_eq!(submissions.len(), 1);
    assert_eq!(first.header("location"), second.header("location"));

    submit(&app, &quiz, &attempt, answers(&quiz, 1, 1))
        .await
        .assert_redirect();
    assert_eq!(submissions_for(&quiz).await?.len(), 1);

    let events = LearningEvent::query()
        .filter(LearningEvent::course_id.eq(quiz.course.id))
        .filter(LearningEvent::kind.eq("assessment.submitted"))
        .count()
        .await?;
    assert_eq!(events, 1);

    let reattempt = start(&app, &quiz, &quiz.learner).await?;
    assert_eq!(reattempt.attempt_number, 2);

    Ok(())
}

#[laravel::test]
async fn concurrent_starts_share_one_attempt(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let url = format!("{}/attempts", learn_url(&quiz));

    let (a, b) = tokio::join!(
        app.post(&url).acting_as(&quiz.learner),
        app.post(&url).acting_as(&quiz.learner)
    );
    a.assert_redirect();
    b.assert_redirect();
    assert_eq!(a.header("location"), b.header("location"));
    app.assert_database_count("assessment_attempts", 1).await;

    Ok(())
}

#[laravel::test]
async fn submitting_another_learners_attempt_is_not_found(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let classmate = User::factory().create().await?;
    enrollments::enroll(&classmate, &quiz.course, "self").await?;
    let attempt = start(&app, &quiz, &classmate).await?;

    submit(&app, &quiz, &attempt, answers(&quiz, 0, 0))
        .await
        .assert_not_found();
    app.assert_database_count("assessment_submissions", 0).await;

    Ok(())
}

#[laravel::test]
async fn grading_methods_choose_the_course_grade(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    let scores = [(1, 1), (0, 0), (0, 1)];
    for (right, other) in scores {
        let attempt = start(&app, &quiz, &quiz.learner).await?;
        submit(&app, &quiz, &attempt, answers(&quiz, right, other))
            .await
            .assert_redirect();
    }
    let gradebook = format!("/dashboard/courses/{}/gradebook", quiz.course.slug);

    for (method, expected) in [
        (GradingMethod::Highest, 100),
        (GradingMethod::Latest, 50),
        (GradingMethod::First, 0),
        (GradingMethod::Average, 50),
    ] {
        update!(quiz.assessment { grading_method: method }).await?;
        app.get(&gradebook)
            .acting_as(&quiz.teacher)
            .await
            .assert_inertia()
            .component("assessments/Gradebook")
            .equals("rows.data.0.cells.0.score", expected)
            .equals("rows.data.0.cells.0.attempts", 3)
            .equals("rows.data.0.overall", expected);
    }

    Ok(())
}

#[laravel::test]
async fn feedback_modes_hide_results_and_answer_keys(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    let closes_at = (laravel::now() + 1.days()).timestamp();
    update!(quiz.assessment { feedback_mode: FeedbackMode::AfterClose, closes_at }).await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    submit(&app, &quiz, &attempt, answers(&quiz, 0, 0))
        .await
        .assert_redirect();
    let submission = submissions_for(&quiz).await?.remove(0);
    assert!(submission.passed);
    let result = format!("{}/results/{}", learn_url(&quiz), submission.id);

    let hidden = app.get(&result).acting_as(&quiz.learner).await;
    hidden
        .assert_inertia()
        .equals("submission.summary.result_visible", false)
        .equals("submission.summary.score", Value::Null)
        .equals("answers_visible", false)
        .missing("review.0.correct_answers")
        .missing("review.0.earned");
    assert!(!hidden.text().contains("correct_answers"));
    app.get(format!("/dashboard/grades/{}", quiz.course.slug))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("items.0.score", Value::Null)
        .equals("overall", Value::Null);

    app.travel(2.days());
    app.get(&result)
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", 100)
        .has("review.0.correct_answers");

    update!(quiz.assessment { feedback_mode: FeedbackMode::Hidden }).await?;
    app.get(&result)
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", Value::Null)
        .missing("review.0.correct_answers");

    update!(quiz.assessment { feedback_mode: FeedbackMode::AfterPassing }).await?;
    app.get(&result)
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.passed", true)
        .has("review.0.correct_answers");

    Ok(())
}

#[laravel::test]
async fn essays_wait_for_manual_grading(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let essay = AssessmentQuestion::factory()
        .essay()
        .for_(AssessmentQuestion::assessment, &quiz.assessment)
        .state(|question, _| question.points(2).position(2))
        .create()
        .await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    let mut body = answers(&quiz, 0, 0);
    body["answers"][essay.id.to_string()] = json!("Ownership prevents data races.");
    submit(&app, &quiz, &attempt, body).await.assert_redirect();

    let submission = submissions_for(&quiz).await?.remove(0);
    assert_eq!(submission.status, SubmissionStatus::Submitted);
    assert!(!submission.passed);

    let base = format!("/dashboard/courses/{}/grading", quiz.course.slug);
    app.get(&base)
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .component("assessments/GradingQueue")
        .has_count("submissions.data", 1);

    app.put(format!("{base}/{}", submission.id))
        .acting_as(&quiz.teacher)
        .json(json!({ "feedback": "Good" }))
        .await
        .assert_invalid(&[&format!("question_scores.{}", essay.id)]);

    app.put(format!("{base}/{}", submission.id))
        .acting_as(&quiz.teacher)
        .json(json!({ "question_scores": { essay.id.to_string(): 1 }, "feedback": "Expand on borrowing.", "returned": true }))
        .await
        .assert_redirect();

    let graded = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(graded.status, SubmissionStatus::Returned);
    assert_eq!(graded.score, 75);
    assert!(graded.passed);
    assert_eq!(graded.graded_by_id, Some(quiz.teacher.id));
    assert_eq!(graded.feedback.as_deref(), Some("Expand on borrowing."));

    app.get(&base)
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .has_count("submissions.data", 0);
    let graded_events = LearningEvent::query()
        .filter(LearningEvent::course_id.eq(quiz.course.id))
        .filter(LearningEvent::kind.eq("assessment.graded"))
        .count()
        .await?;
    assert_eq!(graded_events, 1);

    Ok(())
}

#[laravel::test]
async fn assignments_accept_files_and_are_graded_with_a_rubric(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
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
        .create()
        .await?;
    let base = format!("/dashboard/courses/{}/assessments/{}", course.slug, assignment.id);

    app.post(format!("{base}/rubric-criteria"))
        .acting_as(&teacher)
        .form([("title", "Argument"), ("points", "6")])
        .await
        .assert_redirect();
    app.post(format!("{base}/rubric-criteria"))
        .acting_as(&teacher)
        .form([("title", "Sources"), ("points", "4")])
        .await
        .assert_redirect();
    let criteria = app::models::RubricCriterion::query()
        .filter(app::models::RubricCriterion::assessment_id.eq(assignment.id))
        .order_by(app::models::RubricCriterion::position.asc())
        .get()
        .await?;

    let learn = format!("/learn/{}/assessments/{}", course.slug, assignment.id);
    app.post(format!("{learn}/attempts"))
        .acting_as(&learner)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assignment.id))
        .first_or_fail()
        .await?;
    app.post(format!("{learn}/attempts/{}/submission", attempt.id))
        .acting_as(&learner)
        .attach(
            "file",
            Attachment::from_data(b"%PDF-1.4\n%%EOF\n".to_vec(), "essay.pdf"),
        )
        .form([("response_text", "See attached essay.")])
        .await
        .assert_redirect();

    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assignment.id))
        .first_or_fail()
        .await?;
    assert_eq!(submission.status, SubmissionStatus::Submitted);
    let path = submission.file_url.clone().expect("stored upload");
    disk.assert_exists(&path).await;

    let file_url = format!("/dashboard/courses/{}/submissions/{}/file", course.slug, submission.id);
    app.get(&file_url).acting_as(&teacher).await.assert_ok();
    app.get(&file_url).acting_as(&learner).await.assert_ok();
    let classmate = User::factory().create().await?;
    enrollments::enroll(&classmate, &course, "self").await?;
    app.get(&file_url).acting_as(&classmate).await.assert_not_found();

    let grading = format!("/dashboard/courses/{}/grading/{}", course.slug, submission.id);
    app.put(&grading)
        .acting_as(&teacher)
        .json(json!({ "rubric_scores": { criteria[0].id.to_string(): 5 } }))
        .await
        .assert_invalid(&[&format!("rubric_scores.{}", criteria[1].id)]);
    app.put(&grading)
        .acting_as(&teacher)
        .json(json!({ "rubric_scores": { criteria[0].id.to_string(): 5, criteria[1].id.to_string(): 9 } }))
        .await
        .assert_redirect();

    let graded = AssessmentSubmission::find_or_fail(submission.id).await?;
    assert_eq!(graded.score, 90);
    assert_eq!(graded.status, SubmissionStatus::Graded);
    assert_eq!(
        graded.rubric_scores,
        Some(json!({ criteria[0].id.to_string(): 5, criteria[1].id.to_string(): 4 }))
    );

    Ok(())
}

#[laravel::test]
async fn short_answers_match_case_insensitively(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    update!(
        AssessmentQuestion::query().filter(AssessmentQuestion::id.eq(quiz.other.id)) {
            kind: QuestionType::ShortAnswer,
            options: json!([]),
            correct_answers: json!(["Ownership", "the borrow checker"]),
        }
    )
    .await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    submit(
        &app,
        &quiz,
        &attempt,
        json!({ "answers": { quiz.right.id.to_string(): 0, quiz.other.id.to_string(): "  The   BORROW checker " } }),
    )
    .await
    .assert_redirect();

    assert_eq!(submissions_for(&quiz).await?[0].score, 100);

    Ok(())
}

#[laravel::test]
async fn closed_assessments_cap_deadlines_and_refuse_starts(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    app.freeze_second();
    let closes_at = (laravel::now() + 5.minutes()).timestamp();
    update!(quiz.assessment { time_limit_minutes: 60, closes_at }).await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    assert_eq!(attempt.deadline_at, Some(closes_at));

    app.travel(10.minutes());
    app.post(format!("{}/attempts", learn_url(&quiz)))
        .acting_as(&quiz.learner)
        .await
        .assert_redirect_to(learn_url(&quiz));
    app.assert_database_count("assessment_attempts", 1).await;
    assert_eq!(submissions_for(&quiz).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn gradebook_exports_csv_and_learners_see_their_grades(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let classmate = User::factory().state(|user, _| user.name("=Zed")).create().await?;
    enrollments::enroll(&classmate, &quiz.course, "self").await?;

    let attempt = start(&app, &quiz, &quiz.learner).await?;
    submit(&app, &quiz, &attempt, answers(&quiz, 0, 1))
        .await
        .assert_redirect();

    let response = app
        .get(format!("/dashboard/courses/{}/gradebook/export", quiz.course.slug))
        .acting_as(&quiz.teacher)
        .await;
    response
        .assert_ok()
        .assert_download(&format!("{}-gradebook.csv", quiz.course.slug));
    let csv = response.text();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("Learner,Email,Lesson completion %,"));
    assert!(lines[0].ends_with(",Course grade %,Letter"));
    assert!(csv.contains(&format!("{},{},0,50,50,F", quiz.learner.name, quiz.learner.email)));
    assert!(csv.contains("'=Zed"));

    app.get("/dashboard/grades")
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .component("assessments/Grades")
        .has_count("courses", 1)
        .equals("courses.0.overall", 50);

    app.get(format!("/dashboard/grades/{}", quiz.course.slug))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .component("assessments/CourseGrades")
        .equals("items.0.score", 50)
        .equals("items.0.passed", false);

    Ok(())
}

#[laravel::test]
async fn passing_the_only_required_assessment_completes_the_course(app: Application) -> laravel::Result<()> {
    use app::models::{Certificate, Enrollment, EnrollmentStatus};

    let mut quiz = quiz().await?;
    update!(quiz.assessment { required_for_completion: true, passing_score: 100 }).await?;
    let attempt = start(&app, &quiz, &quiz.learner).await?;

    submit(&app, &quiz, &attempt, answers(&quiz, 0, 0))
        .await
        .assert_redirect();

    let submission = submissions_for(&quiz).await?.remove(0);
    assert!(submission.passed, "expected a pass, got score {}", submission.score);

    let enrollment = Enrollment::find_for(quiz.learner.id, quiz.course.id)
        .await?
        .expect("enrolled");
    assert_eq!(enrollment.status, EnrollmentStatus::Completed);
    assert!(
        Certificate::query()
            .filter(Certificate::user_id.eq(quiz.learner.id) & Certificate::course_id.eq(quiz.course.id))
            .exists()
            .await?
    );

    Ok(())
}
