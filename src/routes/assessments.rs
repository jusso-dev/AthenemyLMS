use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::assessments::{
    attempt_submissions, attempts, bank_imports, bank_questions, course_assessments, grade_categories, grade_letters,
    gradebook, gradebook_exports, grades, grading, learner_assessments, question_banks, question_order, questions,
    results, rubric_criteria, submission_files,
};

/// Routes owned by the `assessments` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.prefix("/dashboard/courses/{course}").group(|route| {
            route.get("/assessments", course_assessments::index);
            route.get("/assessments/create", course_assessments::create);
            route.post("/assessments", course_assessments::store);
            route.get("/assessments/{assessment}", course_assessments::show);
            route.get("/assessments/{assessment}/edit", course_assessments::edit);
            route.put("/assessments/{assessment}", course_assessments::update);
            route.delete("/assessments/{assessment}", course_assessments::destroy);

            route.post("/assessments/{assessment}/questions", questions::store);
            route.put(
                "/assessments/{assessment}/questions/{assessment_question}",
                questions::update,
            );
            route.delete(
                "/assessments/{assessment}/questions/{assessment_question}",
                questions::destroy,
            );
            route.put("/assessments/{assessment}/question-order", question_order::update);
            route.post("/assessments/{assessment}/bank-imports", bank_imports::store);

            route.post("/assessments/{assessment}/rubric-criteria", rubric_criteria::store);
            route.put(
                "/assessments/{assessment}/rubric-criteria/{rubric_criterion}",
                rubric_criteria::update,
            );
            route.delete(
                "/assessments/{assessment}/rubric-criteria/{rubric_criterion}",
                rubric_criteria::destroy,
            );

            route.get("/question-banks", question_banks::index);
            route.post("/question-banks", question_banks::store);
            route.get("/question-banks/{question_bank}", question_banks::show);
            route.put("/question-banks/{question_bank}", question_banks::update);
            route.delete("/question-banks/{question_bank}", question_banks::destroy);
            route.post("/question-banks/{question_bank}/questions", bank_questions::store);
            route.put(
                "/question-banks/{question_bank}/questions/{question_bank_question}",
                bank_questions::update,
            );
            route.delete(
                "/question-banks/{question_bank}/questions/{question_bank_question}",
                bank_questions::destroy,
            );

            route.get("/grading", grading::index);
            route.get("/grading/{assessment_submission}", grading::edit);
            route.put("/grading/{assessment_submission}", grading::update);
            route.get("/submissions/{assessment_submission}/file", submission_files::show);

            route.get("/gradebook", gradebook::show);
            route.get("/gradebook/export", gradebook_exports::show);
            route.post("/grade-categories", grade_categories::store);
            route.put("/grade-categories/{grade_category}", grade_categories::update);
            route.delete("/grade-categories/{grade_category}", grade_categories::destroy);
            route.put("/grade-letters", grade_letters::update);
        });

        route.prefix("/learn/{course}/assessments/{assessment}").group(|route| {
            route.get("/", learner_assessments::show);
            route.post("/attempts", attempts::store);
            route.get("/attempts/{assessment_attempt}", attempts::show);
            route.put("/attempts/{assessment_attempt}", attempts::update);
            route.post("/attempts/{assessment_attempt}/submission", attempt_submissions::store);
            route.get("/results/{assessment_submission}", results::show);
        });

        route.get("/dashboard/grades", grades::index);
        route.get("/dashboard/grades/{course}", grades::show);
    });
}
