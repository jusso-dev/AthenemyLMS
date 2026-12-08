use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::assessments::{
    assessment_files, assessment_overrides, attempt_drafts, attempt_submissions, attempts, bank_imports,
    bank_questions, bank_transfers, course_assessments, grade_categories, grade_letters, grade_overrides, grade_scales,
    gradebook, gradebook_exports, gradebook_reports, grades, grading, learner_assessments, question_banks,
    question_order, questions, results, rubric_criteria, submission_files, submission_workflows,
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

            route.post("/grading-actions", submission_workflows::store);
            route.put("/grading/{assessment_submission}/mark", submission_workflows::update);
            route.post(
                "/assessments/{assessment}/identity-reveal",
                submission_workflows::reveal,
            );
            route.post(
                "/grading/{assessment_submission}/feedback-files",
                assessment_files::store,
            );
            route.get("/assessment-files/{assessment_file}", assessment_files::show);
            route.delete("/assessment-files/{assessment_file}", assessment_files::destroy);
            route.put(
                "/assessment-files/{assessment_file}/annotations",
                assessment_files::update,
            );
            route.get(
                "/assessment-files/{assessment_file}/annotated",
                assessment_files::download,
            );

            route.get("/assessments/{assessment}/overrides", assessment_overrides::index);
            route.post("/assessments/{assessment}/overrides", assessment_overrides::store);
            route.delete(
                "/assessments/{assessment}/overrides/{assessment_override}",
                assessment_overrides::destroy,
            );
            route.post("/assessments/{assessment}/teams", assessment_overrides::store_team);
            route.delete(
                "/assessments/{assessment}/teams/{assessment_team}",
                assessment_overrides::destroy_team,
            );
            route.get("/assessments/{assessment}/statistics", bank_transfers::statistics);
            route.put("/assessments/{assessment}/outcomes", grade_scales::update_links);
            route.post("/assessments/{assessment}/outcome-ratings", grade_scales::rate);

            route.get("/question-banks/{question_bank}/transfer", bank_transfers::show);
            route.post("/question-banks/{question_bank}/transfer", bank_transfers::store);

            route.get("/grade-scales", grade_scales::index);
            route.post("/grade-scales", grade_scales::store);
            route.put("/grade-scales/{grade_scale}", grade_scales::update);
            route.delete("/grade-scales/{grade_scale}", grade_scales::destroy);
            route.post("/grade-outcomes", grade_scales::store_outcome);
            route.delete("/grade-outcomes/{grade_outcome}", grade_scales::destroy_outcome);

            route.post("/grade-overrides", grade_overrides::store);
            route.get("/gradebook/history", gradebook_reports::index);
            route.get("/gradebook/learners/{learner}", gradebook_reports::show);
            route.get("/gradebook/export.xlsx", gradebook_reports::export);
            route.post("/gradebook/import", gradebook_reports::import);
        });

        route.prefix("/learn/{course}/assessments/{assessment}").group(|route| {
            route.get("/", learner_assessments::show);
            route.post("/attempts", attempts::store);
            route.get("/attempts/{assessment_attempt}", attempts::show);
            route.put("/attempts/{assessment_attempt}", attempts::update);
            route.post("/attempts/{assessment_attempt}/submission", attempt_submissions::store);
            route.post("/attempts/{assessment_attempt}/draft", attempt_drafts::update);
            route.get("/results/{assessment_submission}", results::show);
        });

        route.get(
            "/learn/{course}/assessment-files/{assessment_file}",
            assessment_files::show,
        );
        route.get(
            "/learn/{course}/assessment-files/{assessment_file}/annotated",
            assessment_files::download,
        );

        route.get("/dashboard/grades", grades::index);
        route.get("/dashboard/grades/{course}", grades::show);
    });
}
