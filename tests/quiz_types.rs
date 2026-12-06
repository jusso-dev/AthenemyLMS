use app::actions::assessments::questions::display_order;
use app::actions::enrollments;
use app::models::{
    Assessment, AssessmentAttempt, AssessmentQuestion, AssessmentSubmission, Course, QuestionBank,
    QuestionBankQuestion, QuestionType, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

struct Quiz {
    teacher: User,
    learner: User,
    course: Course,
    assessment: Assessment,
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
    let assessment = Assessment::factory().for_(Assessment::course, &course).create().await?;

    Ok(Quiz {
        teacher,
        learner,
        course,
        assessment,
    })
}

fn manage(quiz: &Quiz, path: &str) -> String {
    format!("/dashboard/courses/{}{path}", quiz.course.slug)
}

fn learn(quiz: &Quiz) -> String {
    format!("/learn/{}/assessments/{}", quiz.course.slug, quiz.assessment.id)
}

async fn add(app: &Application, quiz: &Quiz, body: Value) {
    app.post(manage(quiz, &format!("/assessments/{}/questions", quiz.assessment.id)))
        .acting_as(&quiz.teacher)
        .json(body)
        .await
        .assert_redirect();
}

async fn question(quiz: &Quiz, kind: QuestionType) -> laravel::Result<AssessmentQuestion> {
    AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(quiz.assessment.id) & AssessmentQuestion::kind.eq(kind))
        .first_or_fail()
        .await
}

async fn start(app: &Application, quiz: &Quiz) -> laravel::Result<AssessmentAttempt> {
    app.post(format!("{}/attempts", learn(quiz)))
        .acting_as(&quiz.learner)
        .await
        .assert_redirect();
    AssessmentAttempt::query()
        .filter(
            AssessmentAttempt::assessment_id.eq(quiz.assessment.id) & AssessmentAttempt::user_id.eq(quiz.learner.id),
        )
        .filter(AssessmentAttempt::submitted_at.is_null())
        .first_or_fail()
        .await
}

fn shown(question_id: i64, len: usize, authored: usize) -> usize {
    display_order(question_id, len)
        .iter()
        .position(|index| *index == authored)
        .expect("in range")
}

#[laravel::test]
async fn matching_and_numerical_questions_grade_automatically(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    add(
        &app,
        &quiz,
        json!({
            "type": "matching", "prompt": "Match the capitals", "points": 4,
            "stems": ["France", "Japan"], "options": ["Paris", "Tokyo"], "correct": [0, 1],
        }),
    )
    .await;
    add(
        &app,
        &quiz,
        json!({
            "type": "numerical", "prompt": "Length of the rod?", "points": 2,
            "numeric_answer": 2.5, "tolerance": 0.05,
            "units": [{ "unit": "m", "multiplier": 1 }, { "unit": "cm", "multiplier": 100 }],
        }),
    )
    .await;
    app.post(manage(&quiz, &format!("/assessments/{}/questions", quiz.assessment.id)))
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "matching", "prompt": "Bad", "points": 1, "stems": ["only one"], "options": ["a", "b"], "correct": [0] }))
        .await
        .assert_invalid(&["stems"]);

    let matching = question(&quiz, QuestionType::Matching).await?;
    let numerical = question(&quiz, QuestionType::Numerical).await?;
    let attempt = start(&app, &quiz).await?;

    let take = app
        .get(format!("{}/attempts/{}", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .await;
    take.assert_inertia().component("assessments/Take");
    assert!(!take.text().contains("correct_answers"));
    assert!(!take.text().contains("\"value\":2.5"));

    let answer = json!([shown(matching.id, 2, 0), shown(matching.id, 2, 1)]);
    app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": { matching.id.to_string(): answer, numerical.id.to_string(): "252 cm" } }))
        .await
        .assert_redirect();

    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(submission.score, 100);
    assert_eq!(submission.question_scores[matching.id.to_string()], json!(4));
    assert_eq!(submission.question_scores[numerical.id.to_string()], json!(2));

    Ok(())
}

#[laravel::test]
async fn cloze_ordering_drag_and_essay_word_limits(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    add(
        &app,
        &quiz,
        json!({ "type": "cloze", "prompt": "Paris is in {1:SHORTANSWER:=France}; pi is {1:NUMERICAL:=3.14:0.01}.", "points": 2 }),
    )
    .await;
    add(
        &app,
        &quiz,
        json!({ "type": "ordering", "prompt": "Order", "points": 1, "options": ["a", "b", "c"] }),
    )
    .await;
    add(
        &app,
        &quiz,
        json!({ "type": "drag_drop_text", "prompt": "The [[2]] sat on the [[1]].", "points": 2, "options": ["mat", "cat"] }),
    )
    .await;
    add(
        &app,
        &quiz,
        json!({ "type": "long_answer", "prompt": "Reflect", "points": 5, "min_words": 2, "max_words": 50 }),
    )
    .await;
    app.post(manage(&quiz, &format!("/assessments/{}/questions", quiz.assessment.id)))
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "cloze", "prompt": "No gaps here", "points": 1 }))
        .await
        .assert_invalid(&["prompt"]);

    let cloze = question(&quiz, QuestionType::Cloze).await?;
    let ordering = question(&quiz, QuestionType::Ordering).await?;
    let drag = question(&quiz, QuestionType::DragDropText).await?;
    let essay = question(&quiz, QuestionType::LongAnswer).await?;
    assert_eq!(essay.options, json!({ "min_words": 2, "max_words": 50 }));

    let attempt = start(&app, &quiz).await?;
    let take = app
        .get(format!("{}/attempts/{}", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .await;
    let body = take.text();
    assert!(!body.contains("France"), "cloze answers leaked");
    assert!(!body.contains("[[2]]"), "drag gaps leaked");

    let order: Vec<usize> = (0..3).map(|i| shown(ordering.id, 3, i)).collect();
    let drag_answer = json!([shown(drag.id, 2, 1), shown(drag.id, 2, 0)]);
    app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": {
            cloze.id.to_string(): ["france", "3.2"],
            ordering.id.to_string(): order,
            drag.id.to_string(): drag_answer,
            essay.id.to_string(): "A thoughtful reflection.",
        } }))
        .await
        .assert_redirect();
    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        submission.question_scores[cloze.id.to_string()],
        json!(1),
        "half the cloze gaps"
    );
    assert_eq!(submission.question_scores[ordering.id.to_string()], json!(1));
    assert_eq!(submission.question_scores[drag.id.to_string()], json!(2));
    assert_eq!(submission.question_scores[essay.id.to_string()], Value::Null);

    Ok(())
}

#[laravel::test]
async fn bank_edits_create_versions_and_attempts_keep_theirs(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    let bank = create!(QuestionBank {
        course_id: quiz.course.id,
        title: "Pool",
    })
    .await?;
    let original = create!(QuestionBankQuestion {
        question_bank_id: bank.id,
        prompt: "Original wording",
        options: json!(["A", "B"]),
        correct_answers: json!([0]),
        points: 1,
        tags: json!([]),
    })
    .await?;
    update!(quiz.assessment { question_bank_id: bank.id }).await?;

    let attempt = start(&app, &quiz).await?;

    app.put(manage(&quiz, &format!("/question-banks/{}/questions/{}", bank.id, original.id)))
        .acting_as(&quiz.teacher)
        .json(json!({ "type": "multiple_choice", "prompt": "Edited wording", "options": ["A", "B"], "correct": [1], "points": 1 }))
        .await
        .assert_redirect();

    let versions = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(bank.id))
        .order_by(QuestionBankQuestion::id.asc())
        .get()
        .await?;
    assert_eq!(versions.len(), 2);
    assert!(versions[0].superseded_at.is_some());
    assert_eq!((versions[1].version, versions[1].family_id), (2, Some(original.id)));

    // The open attempt still shows (and grades) the version it started with...
    let take = app
        .get(format!("{}/attempts/{}", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .await;
    assert!(take.text().contains("Original wording"));
    app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": { (-original.id).to_string(): 0 } }))
        .await
        .assert_redirect();
    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    assert_eq!(submission.score, 100);

    // ...and the bank shows only the current version, so the old one can't be edited again.
    app.get(manage(&quiz, &format!("/question-banks/{}", bank.id)))
        .acting_as(&quiz.teacher)
        .await
        .assert_inertia()
        .has_count("questions", 1)
        .equals("questions.0.prompt", "Edited wording");
    app.put(manage(
        &quiz,
        &format!("/question-banks/{}/questions/{}", bank.id, original.id),
    ))
    .acting_as(&quiz.teacher)
    .json(json!({ "type": "multiple_choice", "prompt": "x", "options": ["A", "B"], "correct": [0], "points": 1 }))
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn banks_round_trip_through_moodle_xml_and_gift(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let bank = create!(QuestionBank {
        course_id: quiz.course.id,
        title: "Transfer bank",
    })
    .await?;
    let base = manage(&quiz, &format!("/question-banks/{}", bank.id));
    for body in [
        json!({ "type": "multiple_choice", "prompt": "Pick gold", "options": ["Gold", "Navy"], "correct": [0], "points": 2 }),
        json!({ "type": "numerical", "prompt": "g in m/s²", "numeric_answer": 9.81, "tolerance": 0.01, "points": 1 }),
        json!({ "type": "matching", "prompt": "Match", "stems": ["a", "b"], "options": ["A", "B"], "correct": [0, 1], "points": 1 }),
        json!({ "type": "cloze", "prompt": "Capital: {1:SHORTANSWER:=Paris}", "points": 1 }),
    ] {
        app.post(format!("{base}/questions"))
            .acting_as(&quiz.teacher)
            .json(body)
            .await
            .assert_redirect();
    }

    let xml = app
        .get(format!("{base}/transfer?format=xml"))
        .acting_as(&quiz.teacher)
        .await;
    xml.assert_ok();
    let xml = xml.text();
    assert!(xml.contains("<question type=\"cloze\">"));
    let gift = app
        .get(format!("{base}/transfer?format=gift"))
        .acting_as(&quiz.teacher)
        .await
        .text();
    assert!(gift.contains("{=Gold ~Navy}"));

    let target = create!(QuestionBank {
        course_id: quiz.course.id,
        title: "Imported",
    })
    .await?;
    let target_url = manage(&quiz, &format!("/question-banks/{}/transfer", target.id));
    app.post(&target_url)
        .acting_as(&quiz.teacher)
        .attach("file", Attachment::from_data(xml.into_bytes(), "bank.xml"))
        .await
        .assert_redirect();
    app.post(&target_url)
        .acting_as(&quiz.teacher)
        .attach("file", Attachment::from_data(gift.into_bytes(), "bank.txt"))
        .await
        .assert_redirect();

    let source: Vec<QuestionBankQuestion> = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(bank.id))
        .order_by(QuestionBankQuestion::id.asc())
        .get()
        .await?;
    let imported: Vec<QuestionBankQuestion> = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(target.id))
        .order_by(QuestionBankQuestion::id.asc())
        .get()
        .await?;
    assert_eq!(imported.len(), 7, "4 from XML + 3 GIFT-expressible");
    for (from, to) in source.iter().zip(&imported) {
        assert_eq!(
            (
                from.kind,
                &from.prompt,
                &from.options,
                &from.correct_answers,
                from.points
            ),
            (to.kind, &to.prompt, &to.options, &to.correct_answers, to.points)
        );
    }

    app.post(&target_url)
        .acting_as(&quiz.teacher)
        .attach(
            "file",
            Attachment::from_data(b"<!DOCTYPE x [<!ENTITY a \"b\">]><quiz/>".to_vec(), "evil.xml"),
        )
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn per_user_quiz_overrides_extend_attempts_and_time(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    update!(quiz.assessment { max_attempts: 1, time_limit_minutes: 10 }).await?;
    AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &quiz.assessment)
        .create()
        .await?;

    let attempt = start(&app, &quiz).await?;
    app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": {} }))
        .await
        .assert_redirect();

    app.post(format!("{}/attempts", learn(&quiz)))
        .acting_as(&quiz.learner)
        .await
        .assert_redirect();
    assert_eq!(
        AssessmentAttempt::query()
            .filter(AssessmentAttempt::user_id.eq(quiz.learner.id))
            .count()
            .await?,
        1,
        "the attempt limit applies without an override"
    );

    app.post(manage(&quiz, &format!("/assessments/{}/overrides", quiz.assessment.id)))
        .acting_as(&quiz.teacher)
        .json(json!({ "user_id": quiz.learner.id, "max_attempts": 2, "time_limit_minutes": 45 }))
        .await
        .assert_redirect();
    app.post(manage(&quiz, &format!("/assessments/{}/overrides", quiz.assessment.id)))
        .acting_as(&quiz.teacher)
        .json(json!({ "user_id": quiz.learner.id }))
        .await
        .assert_invalid(&["due_at"]);

    let second = start(&app, &quiz).await?;
    assert_eq!(second.attempt_number, 2);
    let minutes = (second.deadline_at.expect("timed").as_second() - second.started_at.as_second()) / 60;
    assert_eq!(minutes, 45);

    app.get(learn(&quiz))
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("assessment.max_attempts", 2)
        .equals("assessment.has_override", true);

    Ok(())
}

#[laravel::test]
async fn review_options_control_what_learners_see(app: Application) -> laravel::Result<()> {
    let mut quiz = quiz().await?;
    let question = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &quiz.assessment)
        .create()
        .await?;
    let none = json!({ "correctness": false, "marks": false, "feedback": false, "answer": false });
    let marks_only = json!({ "correctness": true, "marks": true, "feedback": false, "answer": false });
    update!(quiz.assessment {
        review_options: json!({ "during": none, "immediately": marks_only, "open": none, "closed": none }),
        questions_per_page: 1,
    })
    .await?;

    let attempt = start(&app, &quiz).await?;
    app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
        .acting_as(&quiz.learner)
        .header("x-inertia", "true")
        .json(json!({ "answers": { question.id.to_string(): 0 } }))
        .await
        .assert_redirect();
    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first_or_fail()
        .await?;
    let result = format!("{}/results/{}", learn(&quiz), submission.id);

    app.get(&result)
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", 100)
        .equals("review.0.correct", true)
        .missing("review.0.correct_answers");

    app.travel(10.minutes());
    app.get(&result)
        .acting_as(&quiz.learner)
        .await
        .assert_inertia()
        .equals("submission.summary.score", Value::Null)
        .missing("review.0.earned");

    Ok(())
}

#[laravel::test]
async fn statistics_report_facility_and_discrimination(app: Application) -> laravel::Result<()> {
    let quiz = quiz().await?;
    let easy = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &quiz.assessment)
        .create()
        .await?;
    let hard = AssessmentQuestion::factory()
        .for_(AssessmentQuestion::assessment, &quiz.assessment)
        .state(|question, _| question.position(1))
        .create()
        .await?;

    for (index, (easy_answer, hard_answer)) in [(0, 0), (0, 0), (0, 1), (1, 1)].into_iter().enumerate() {
        let learner = if index == 0 {
            quiz.learner.clone()
        } else {
            User::factory().create().await?
        };
        enrollments::enroll(&learner, &quiz.course, "self").await?;
        app.post(format!("{}/attempts", learn(&quiz)))
            .acting_as(&learner)
            .await
            .assert_redirect();
        let attempt = AssessmentAttempt::query()
            .filter(AssessmentAttempt::user_id.eq(learner.id))
            .first_or_fail()
            .await?;
        app.post(format!("{}/attempts/{}/submission", learn(&quiz), attempt.id))
            .acting_as(&learner)
            .header("x-inertia", "true")
            .json(json!({ "answers": { easy.id.to_string(): easy_answer, hard.id.to_string(): hard_answer } }))
            .await
            .assert_redirect();
    }

    app.get(manage(
        &quiz,
        &format!("/assessments/{}/statistics", quiz.assessment.id),
    ))
    .acting_as(&quiz.teacher)
    .await
    .assert_inertia()
    .component("assessments/Statistics")
    .equals("report.attempts", 4)
    .equals("report.questions.0.facility", 75.0)
    .equals("report.questions.1.facility", 50.0)
    .has("report.questions.1.discrimination");
    app.get(manage(
        &quiz,
        &format!("/assessments/{}/statistics", quiz.assessment.id),
    ))
    .acting_as(&quiz.learner)
    .await
    .assert_not_found();

    Ok(())
}
