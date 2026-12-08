use laravel::db::seeder;
use laravel::model::create;
use serde_json::json;

use crate::actions::assessments::{attempts, grading};
use crate::models::{
    Assessment, AssessmentQuestion, AssessmentType, Course, GradeCategory, QuestionBank, QuestionBankQuestion,
    QuestionType, RubricCriterion, User,
};

/// Demo assessment data on Learning Design Foundations: a weighted gradebook, a quiz linked to a
/// question bank, an assignment with a rubric, and submissions from the seeded student.
#[seeder]
pub async fn assessments() -> laravel::Result<()> {
    let Some(course) = Course::query()
        .filter(Course::slug.eq("learning-design-foundations"))
        .first()
        .await?
    else {
        return Ok(());
    };
    if Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .exists()
        .await?
    {
        return Ok(());
    }
    let teacher = User::find_or_fail(course.instructor_id).await?;
    let student = User::query()
        .filter(User::email.eq("student@athenemy.test"))
        .first()
        .await?;

    let quizzes = create!(GradeCategory {
        course_id: course.id,
        name: "Quizzes",
        weight: 40,
    })
    .await?;
    let projects = create!(GradeCategory {
        course_id: course.id,
        name: "Projects",
        weight: 60,
        position: 1,
    })
    .await?;

    let bank = create!(QuestionBank {
        course_id: course.id,
        title: "Learning design fundamentals",
        description: "Shared pool for the module checks.",
    })
    .await?;
    for (prompt, options, correct) in [
        (
            "Which model starts with analysis and ends with evaluation?",
            json!(["ADDIE", "SAM", "Kirkpatrick"]),
            json!([0]),
        ),
        (
            "Bloom's taxonomy describes levels of…",
            json!(["Cognitive complexity", "Learner motivation", "Course pricing"]),
            json!([0]),
        ),
        (
            "Kirkpatrick level 3 measures…",
            json!(["Reaction", "Behaviour change", "Results"]),
            json!([1]),
        ),
        (
            "Spaced repetition improves long-term retention.",
            json!(["True", "False"]),
            json!([0]),
        ),
    ] {
        create!(QuestionBankQuestion {
            question_bank_id: bank.id,
            kind: if options.as_array().is_some_and(|o| o.len() == 2) {
                QuestionType::TrueFalse
            } else {
                QuestionType::MultipleChoice
            },
            prompt,
            options,
            correct_answers: correct,
        })
        .await?;
    }

    let quiz = create!(Assessment {
        course_id: course.id,
        question_bank_id: bank.id,
        grade_category_id: quizzes.id,
        title: "Foundations check",
        description: "Two questions of your own plus two drawn from the fundamentals bank.",
        passing_score: 60,
        random_question_count: 4,
        max_attempts: 3,
    })
    .await?;
    create!(AssessmentQuestion {
        assessment_id: quiz.id,
        prompt: "Learning objectives should be…",
        options: json!(["Measurable", "Vague", "Optional"]),
        correct_answers: json!([0]),
    })
    .await?;
    create!(AssessmentQuestion {
        assessment_id: quiz.id,
        kind: QuestionType::ShortAnswer,
        prompt: "Name the 'A' in ADDIE that comes first.",
        options: json!([]),
        correct_answers: json!(["Analysis", "Analyse", "Analyze"]),
        position: 1,
    })
    .await?;

    let project = create!(Assessment {
        course_id: course.id,
        grade_category_id: projects.id,
        kind: AssessmentType::Assignment,
        title: "Design a micro-lesson",
        description: "Upload or paste a one-page plan for a 10-minute micro-lesson.",
        passing_score: 50,
        position: 1,
    })
    .await?;
    let mut criteria = Vec::new();
    for (position, (title, points)) in [
        ("Clear objective", 4),
        ("Activity design", 4),
        ("Assessment alignment", 2),
    ]
    .into_iter()
    .enumerate()
    {
        criteria.push(
            create!(RubricCriterion {
                assessment_id: project.id,
                title,
                points,
                position: position as i32,
            })
            .await?,
        );
    }

    let Some(student) = student else {
        return Ok(());
    };

    let attempt = attempts::start(&course, &quiz, &student)
        .await?
        .map_err(|blocked| laravel::Error::msg(blocked.message()))?;
    let questions = attempts::questions_for(&attempt).await?;
    let answers: serde_json::Map<String, serde_json::Value> = questions
        .iter()
        .map(|question| {
            let answer = match question.kind {
                QuestionType::ShortAnswer => json!("Analysis"),
                _ => question.correct_answers.get(0).cloned().unwrap_or(json!(0)),
            };
            (question.id.to_string(), answer)
        })
        .collect();
    attempts::submit(
        &course,
        &quiz,
        &student,
        attempt.id,
        attempts::Work {
            answers: serde_json::Value::Object(answers),
            ..attempts::Work::default()
        },
    )
    .await?;

    let attempt = attempts::start(&course, &project, &student)
        .await?
        .map_err(|blocked| laravel::Error::msg(blocked.message()))?;
    let submission = attempts::submit(
        &course,
        &project,
        &student,
        attempt.id,
        attempts::Work {
            response_text: Some("Objective: learners can write one measurable objective. Activity: rewrite three vague goals. Check: peer review against a checklist.".into()),
            ..attempts::Work::default()
        },
    )
    .await?;
    grading::grade(
        &course,
        &project,
        submission,
        &teacher,
        grading::Grade {
            score: None,
            rubric_scores: criteria
                .iter()
                .zip([4, 3, 1])
                .map(|(criterion, points)| (criterion.id, points))
                .collect(),
            question_scores: Default::default(),
            feedback: Some("Strong objective. Tie the peer check back to the objective wording.".into()),
            scale_value: None,
            workflow_state: None,
            returned: false,
        },
    )
    .await?;

    Ok(())
}
