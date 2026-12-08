use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("question_banks", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("course_id").nullable().constrained().cascade_on_delete();
            table.string("title");
            table.text("description").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("question_bank_questions", |table| {
            table.id();
            table.foreign_id("question_bank_id").constrained().cascade_on_delete();
            table.string("type").default("multiple_choice");
            table.text("prompt");
            table.jsonb("options").default("[]");
            table.jsonb("correct_answers").default("[]");
            table.integer("points").default(1);
            table.jsonb("tags").default("[]");
            table.text("explanation").nullable();
            table.timestamps();

            table.index(["question_bank_id", "type"]);
        })
        .await?;

    tx.schema()
        .create("assessments", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("section_id").nullable().references("course_sections").null_on_delete();
            table.foreign_id("question_bank_id").nullable().constrained().null_on_delete();
            table.string("title");
            table.text("description").nullable();
            table.string("type").default("quiz");
            table.integer("passing_score").default(70);
            table.boolean("required_for_completion").default(false);
            table.integer("max_attempts").nullable();
            table.integer("time_limit_minutes").nullable();
            table.string("feedback_mode").default("immediate");
            table.string("grading_method").default("highest");
            table.boolean("shuffle_questions").default(false);
            table.integer("random_question_count").nullable();
            table.timestamp("opens_at").nullable();
            table.timestamp("closes_at").nullable();
            table.integer("position").default(0);
            table.timestamps();

            table.index(["course_id", "required_for_completion"]);
        })
        .await?;

    tx.schema()
        .create("assessment_questions", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.string("type").default("multiple_choice");
            table.text("prompt");
            table.jsonb("options").default("[]");
            table.jsonb("correct_answers").default("[]");
            table.text("explanation").nullable();
            table.integer("points").default(1);
            table.integer("position").default(0);
            table.timestamps();

            table.index(["assessment_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("rubric_criteria", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("description").nullable();
            table.integer("points").default(1);
            table.jsonb("levels").default("[]");
            table.integer("position").default(0);
            table.timestamps();

            table.index(["assessment_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("assessment_attempts", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("attempt_number");
            table.jsonb("question_ids").default("[]");
            table.timestamp("started_at").use_current();
            table.timestamp("deadline_at").nullable();
            table.timestamp("submitted_at").nullable();

            table.unique(["assessment_id", "user_id", "attempt_number"]);
            table.index(["assessment_id", "user_id", "submitted_at"]);
        })
        .await?;

    tx.schema()
        .create("assessment_submissions", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("attempt_id").nullable().unique().references("assessment_attempts").null_on_delete();
            table.integer("attempt_number").default(1);
            table.jsonb("answers").default("{}");
            table.text("response_text").nullable();
            table.string("file_url").length(2048).nullable();
            table.integer("score").default(0);
            table.boolean("passed").default(false);
            table.string("status").default("graded");
            table.text("feedback").nullable();
            table.jsonb("rubric_scores").nullable();
            table.foreign_id("graded_by_id").nullable().references("users").null_on_delete();
            table.timestamp("graded_at").nullable();
            table.timestamps();

            table.index(["user_id", "passed"]);
            table.index(["assessment_id", "user_id"]);
        })
        .await
}
