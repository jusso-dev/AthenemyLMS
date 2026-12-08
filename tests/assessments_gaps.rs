use app::actions::enrollments;
use app::models::{
    Assessment, AssessmentAttempt, AssessmentQuestion, AssessmentSubmission, Course, GradeCategory, GradeLetter,
    LearningEvent, QuestionBank, QuestionBankQuestion, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

struct Quiz {
    teacher: User,
    learner: User,
    course: Course,
    assessment: Assessment,
    question: AssessmentQuestion,
}

async fn quiz() -> laravel::Result<Quiz> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = Course::factory()
        .published()
        .for_(Course::instructor, &teacher)
        .create()
        .await?;
    enrollments::enroll(&learner, &course, "self").await?;
    let assessment = create!(Assessment::factory() {
        course: &course,
        required_for_completion: true,
        max_attempts: 1,
    })
    .await?;
    let question = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &assessment)
        .create()
        .await?;

    Ok(Quiz {
        teacher,
        learner,
        course,
        assessment,
        question,
    })
}

fn learn_url(quiz: &Quiz) -> String {
    format!("/learn/{}/assessments/{}", quiz.course.slug, quiz.assessment.id)
}

async fn take(app: &Application, quiz: &Quiz, user: &User, answers: Value) -> laravel::Result<AssessmentAttempt> {
    app.post(format!("{}/attempts", learn_url(quiz)))
        .acting_as(user)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(quiz.assessment.id) & AssessmentAttempt::user_id.eq(user.id))
        .filter(AssessmentAttempt::submitted_at.is_null())
        .first_or_fail()
        .await?;
    app.post(format!("{}/attempts/{}/submission", learn_url(quiz), attempt.id))
        .acting_as(user)
        .header("x-inertia", "true")
        .json(json!({ "answers": answers }))
        .await
        .assert_redirect();

    Ok(attempt)
}

#[laravel::test]
async fn teacher_previews_never_reach_the_gradebook_events_or_attempt_limits(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let answers = json!({ quiz.question.id.to_string(): 0 });

    app.get(learn_url(&quiz))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .equals("preview", true)
        .equals("blocked", Value::Null);
    take(&app, &quiz, &quiz.teacher, answers.clone()).await?;
    take(&app, &quiz, &quiz.teacher, answers.clone()).await?;

    let previews = AssessmentSubmission::query()
        .filter(AssessmentSubmission::user_id.eq(quiz.teacher.id))
        .get()
        .await?;
    assert_eq!(previews.len(), 1, "a new preview replaces the previous one");
    assert!(previews[0].is_preview && previews[0].passed);
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::user_id.eq(quiz.teacher.id))
            .count()
            .await?,
        0
    );

    take(&app, &quiz, &quiz.learner, answers).await?;
    app.get(format!("/dashboard/courses/{}/gradebook", quiz.course.slug))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .has_count("rows.data", 1)
        .equals("rows.data.0.user_id", quiz.learner.id)
        .equals("rows.data.0.cells.0.attempts", 1);
    app.get(format!("/dashboard/courses/{}/grading?all=1", quiz.course.slug))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .has_count("submissions.data", 1);

    Ok(())
}

#[laravel::test]
async fn linked_banks_are_drawn_live_and_snapshotted_on_the_attempt(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let bank = create!(QuestionBank {
        course_id: quiz.course.id,
        title: "Pool"
    })
    .await?;
    let mut pooled = Vec::new();
    for prompt in ["Bank one", "Bank two", "Bank three"] {
        pooled.push(
            create!(QuestionBankQuestion {
                question_bank_id: bank.id,
                prompt,
                options: json!(["Yes", "No"]),
                correct_answers: json!([1]),
            })
            .await?,
        );
    }
    let mut assessment = quiz.assessment.clone();
    update!(assessment {
        question_bank_id: bank.id,
        random_question_count: 3,
        max_attempts: None::<i32>,
    })
    .await?;

    app.post(format!("{}/attempts", learn_url(&quiz)))
        .acting_as(&quiz.learner)
        .await
        .assert_redirect();
    let attempt = AssessmentAttempt::query()
        .filter(AssessmentAttempt::user_id.eq(quiz.learner.id))
        .first_or_fail()
        .await?;
    let snapshot = attempt.question_snapshot.clone().unwrap();
    assert_eq!(snapshot.as_array().unwrap().len(), 3);
    assert_eq!(
        AssessmentQuestion::query()
            .filter(AssessmentQuestion::assessment_id.eq(quiz.assessment.id))
            .count()
            .await?,
        1,
        "drawing from the bank doesn't copy questions into the assessment"
    );

    let mut edited = pooled[0].clone();
    update!(edited {
        prompt: "Edited later",
        correct_answers: json!([0])
    })
    .await?;

    let answers: serde_json::Map<String, Value> = snapshot
        .as_array()
        .unwrap()
        .iter()
        .map(|question| {
            let id = question["id"].as_i64().unwrap();
            (id.to_string(), json!(if id < 0 { 1 } else { 0 }))
        })
        .collect();
    app.post(format!("{}/attempts/{}/submission", learn_url(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": answers }))
        .await
        .assert_redirect();

    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(submission.score, 100, "grading uses the snapshot, not the edited bank");

    Ok(())
}

#[laravel::test]
async fn weighted_categories_and_letters_drive_the_course_total(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let homework = create!(Assessment::factory() {
        course: &quiz.course,
        title: "Homework",
        position: 1,
    })
    .await?;
    let homework_question = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &homework)
        .create()
        .await?;
    let base = format!("/dashboard/courses/{}", quiz.course.slug);

    app.post(format!("{base}/grade-categories"))
        .acting_as(&quiz.teacher)
        .form([("name", "Exams"), ("weight", "75")])
        .await
        .assert_redirect();
    app.post(format!("{base}/grade-categories"))
        .acting_as(&quiz.teacher)
        .form([("name", "Too much"), ("weight", "30")])
        .await
        .assert_invalid(&["weight"]);
    app.post(format!("{base}/grade-categories"))
        .acting_as(&quiz.teacher)
        .form([("name", "Homework"), ("weight", "25")])
        .await
        .assert_redirect();
    let categories = GradeCategory::query()
        .filter(GradeCategory::course_id.eq(quiz.course.id))
        .order_by(GradeCategory::position.asc())
        .get()
        .await?;
    let mut exam = quiz.assessment.clone();
    update!(exam {
        grade_category_id: categories[0].id
    })
    .await?;
    let mut work = homework.clone();
    update!(work {
        grade_category_id: categories[1].id
    })
    .await?;

    take(&app, &quiz, &quiz.learner, json!({ quiz.question.id.to_string(): 0 })).await?;
    let homework_quiz = Quiz {
        assessment: homework,
        question: homework_question,
        teacher: quiz.teacher.clone(),
        learner: quiz.learner.clone(),
        course: quiz.course.clone(),
    };
    take(
        &app,
        &homework_quiz,
        &quiz.learner,
        json!({ homework_quiz.question.id.to_string(): 1 }),
    )
    .await?;

    app.put(format!("{base}/grade-letters"))
        .acting_as(&quiz.teacher)
        .json(json!({ "letters": [{ "letter": "Pass", "min_score": 70 }, { "letter": "Fail", "min_score": 0 }] }))
        .await
        .assert_redirect();
    assert_eq!(
        GradeLetter::query()
            .filter(GradeLetter::course_id.eq(quiz.course.id))
            .count()
            .await?,
        2
    );
    app.put(format!("{base}/grade-letters"))
        .acting_as(&quiz.teacher)
        .json(json!({ "letters": [{ "letter": "A", "min_score": 50 }] }))
        .await
        .assert_invalid(&["letters"]);

    app.get(format!("{base}/gradebook"))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .has_count("categories", 2)
        .equals("rows.data.0.categories", json!([100, 0]))
        .equals("rows.data.0.overall", 75)
        .equals("rows.data.0.letter", "Pass");

    let csv = app
        .get(format!("{base}/gradebook/export"))
        .acting_as(&quiz.teacher)
        .await
        .assert_ok()
        .text();
    let header = csv.lines().next().unwrap();
    assert!(header.ends_with("Exams (75%),Homework (25%),Course grade %,Letter"));
    assert!(csv.contains(",100,0,100,0,75,Pass"));

    let outsider = User::factory().instructor().create().await?;
    app.post(format!("{base}/grade-categories"))
        .acting_as(&outsider)
        .form([("name", "Mine"), ("weight", "10")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_gradebook_paginates_large_classes(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    for _ in 0..55 {
        let learner = User::factory().create().await?;
        enrollments::enroll(&learner, &quiz.course, "self").await?;
    }

    app.get(format!("/dashboard/courses/{}/gradebook?page=2", quiz.course.slug))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .equals("rows.total", 56)
        .has_count("rows.data", 6);

    Ok(())
}
