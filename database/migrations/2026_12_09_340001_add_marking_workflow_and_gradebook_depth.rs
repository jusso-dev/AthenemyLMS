use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("grade_scales", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("course_id").nullable().constrained().cascade_on_delete();
            table.string("name");
            table.jsonb("items").default("[]");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("grade_outcomes", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("course_id").nullable().constrained().cascade_on_delete();
            table.string("short_name").length(100);
            table.string("full_name");
            table.foreign_id("scale_id").references("grade_scales").cascade_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("assessments", |table| {
            table.boolean("marking_workflow").default(false);
            table.string("moderation_method").default("moderator");
            table.boolean("blind_marking").default(false);
            table.timestamp("identities_revealed_at").nullable();
            table.boolean("team_submission").default(false);
            table.timestamp("due_at").nullable();
            table.timestamp("grading_due_at").nullable();
            table.integer("late_penalty_per_day").default(0);
            table.integer("late_penalty_max").default(100);
            table.text("submission_statement").nullable();
            table.integer("word_limit").nullable();
            table.jsonb("accepted_file_types").default("[]");
            table.integer("max_files").default(1);
            table.boolean("drafts_enabled").default(false);
            table.string("reopen_method").default("attempt_limit");
            table.foreign_id("scale_id").nullable().references("grade_scales").null_on_delete();
            table.integer("grade_weight").default(1);
            table.timestamp("grades_hidden_until").nullable();
            table.integer("questions_per_page").default(0);
            table.jsonb("review_options").nullable();
        })
        .await?;

    tx.schema()
        .create("assessment_teams", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.string("name");
            table.foreign_id("cohort_id").nullable().constrained().null_on_delete();
            table.timestamps();

            table.index(["assessment_id"]);
        })
        .await?;

    tx.schema()
        .create("assessment_team_members", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("team_id").references("assessment_teams").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["assessment_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .alter("assessment_attempts", |table| {
            table.text("draft_text").nullable();
        })
        .await?;

    tx.schema()
        .alter("assessment_submissions", |table| {
            table.string("workflow_state").default("not_marked");
            table.timestamp("released_at").nullable();
            table.foreign_id("team_id").nullable().references("assessment_teams").null_on_delete();
            table.big_integer("team_submission_id").nullable();
            table.boolean("team_override").default(false);
            table.integer("raw_score").nullable();
            table.integer("late_minutes").default(0);
            table.integer("late_penalty").default(0);
            table.integer("scale_value").nullable();
            table.timestamp("reopened_at").nullable();

            table.index(["assessment_id", "workflow_state"]);
            table.index(["team_submission_id"]);
        })
        .await?;

    tx.schema()
        .create("assessment_participants", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("number");
            table.timestamps();

            table.unique(["assessment_id", "user_id"]);
            table.unique(["assessment_id", "number"]);
        })
        .await?;

    tx.schema()
        .create("submission_markers", |table| {
            table.id();
            table
                .foreign_id("submission_id")
                .references("assessment_submissions")
                .cascade_on_delete();
            table.foreign_id("marker_id").references("users").cascade_on_delete();
            table.integer("score").nullable();
            table.integer("scale_value").nullable();
            table.text("feedback").nullable();
            table.timestamp("graded_at").nullable();
            table.timestamps();

            table.unique(["submission_id", "marker_id"]);
            table.index(["marker_id"]);
        })
        .await?;

    tx.schema()
        .create("assessment_files", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table
                .foreign_id("attempt_id")
                .nullable()
                .references("assessment_attempts")
                .cascade_on_delete();
            table
                .foreign_id("submission_id")
                .nullable()
                .references("assessment_submissions")
                .cascade_on_delete();
            table.foreign_id("uploaded_by_id").nullable().references("users").null_on_delete();
            table.string("role").length(32).default("submission");
            table.string("path").length(2048);
            table.string("name");
            table.big_integer("size").default(0);
            table.timestamps();

            table.index(["submission_id", "role"]);
            table.index(["attempt_id"]);
        })
        .await?;

    tx.schema()
        .create("submission_annotations", |table| {
            table.id();
            table.foreign_id("file_id").references("assessment_files").cascade_on_delete();
            table.integer("page");
            table.jsonb("items").default("[]");
            table.foreign_id("updated_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["file_id", "page"]);
        })
        .await?;

    tx.schema()
        .create("assessment_overrides", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("team_id").nullable().references("assessment_teams").cascade_on_delete();
            table.timestamp("due_at").nullable();
            table.timestamp("closes_at").nullable();
            table.integer("time_limit_minutes").nullable();
            table.integer("max_attempts").nullable();
            table.timestamps();

            table.index(["assessment_id", "user_id"]);
            table.index(["assessment_id", "team_id"]);
        })
        .await?;

    tx.schema()
        .create("assessment_outcomes", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("outcome_id").references("grade_outcomes").cascade_on_delete();
            table.timestamps();

            table.unique(["assessment_id", "outcome_id"]);
        })
        .await?;

    tx.schema()
        .create("outcome_ratings", |table| {
            table.id();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.foreign_id("outcome_id").references("grade_outcomes").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("scale_value");
            table.foreign_id("rated_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["assessment_id", "outcome_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("grade_overrides", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("assessment_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("item_key").length(64);
            table.integer("score").nullable();
            table.boolean("locked").default(false);
            table.text("feedback").nullable();
            table.foreign_id("overridden_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["course_id", "user_id", "item_key"]);
        })
        .await?;

    tx.schema()
        .create("grade_history", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("assessment_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.big_integer("submission_id").nullable();
            table.string("action").length(64);
            table.integer("old_score").nullable();
            table.integer("new_score").nullable();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.text("note").nullable();
            table.timestamps();

            table.index(["course_id", "user_id"]);
            table.index(["course_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .alter("grade_categories", |table| {
            table.string("aggregation").default("inherit");
        })
        .await?;

    tx.schema()
        .alter("question_bank_questions", |table| {
            table.integer("version").default(1);
            table.big_integer("family_id").nullable();
            table.timestamp("superseded_at").nullable();

            table.index(["question_bank_id", "superseded_at"]);
            table.index(["family_id"]);
        })
        .await
}
