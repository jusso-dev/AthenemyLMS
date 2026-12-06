use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("collaborative_activities", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table
                .foreign_id("section_id")
                .nullable()
                .references("course_sections")
                .null_on_delete();
            table.string("kind").length(32);
            table.string("title");
            table.text("intro").nullable();
            table.integer("position").default(0);
            table.jsonb("settings").default("{}");
            table.timestamp("opens_at").nullable();
            table.timestamp("closes_at").nullable();
            table.foreign_id("assessment_id").nullable().references("assessments").null_on_delete();
            table
                .foreign_id("secondary_assessment_id")
                .nullable()
                .references("assessments")
                .null_on_delete();
            table.timestamps();

            table.index(["course_id", "kind"]);
        })
        .await?;

    tx.schema()
        .create("workshop_criteria", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.text("description");
            table.integer("max_score").default(10);
            table.integer("weight").default(1);
            table.jsonb("levels").default("[]");
            table.integer("position").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("workshop_submissions", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.string("title");
            table.text("body");
            table.boolean("example").default(false);
            table.double("grade").nullable();
            table.double("grade_override").nullable();
            table.text("feedback").nullable();
            table.timestamps();

            table.index(["activity_id", "author_id"]);
        })
        .await?;

    tx.schema()
        .create("workshop_assessments", |table| {
            table.id();
            table
                .foreign_id("submission_id")
                .references("workshop_submissions")
                .cascade_on_delete();
            table.foreign_id("reviewer_id").references("users").cascade_on_delete();
            table.double("grade").nullable();
            table.jsonb("scores").default("{}");
            table.text("feedback").nullable();
            table.double("grading_grade").nullable();
            table.double("grading_grade_override").nullable();
            table.integer("weight").default(1);
            table.timestamp("assessed_at").nullable();
            table.timestamps();

            table.unique(["submission_id", "reviewer_id"]);
            table.index(["reviewer_id"]);
        })
        .await?;

    tx.schema()
        .create("glossary_categories", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("name");
            table.timestamps();

            table.unique(["activity_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("glossary_entries", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.string("concept");
            table.text("definition");
            table.jsonb("aliases").default("[]");
            table.jsonb("category_ids").default("[]");
            table.boolean("approved").default(false);
            table.timestamp("approved_at").nullable();
            table.foreign_id("approved_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.index(["activity_id", "concept"]);
        })
        .await?;

    tx.schema()
        .create("activity_ratings", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("item_type").length(32);
            table.big_integer("item_id");
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("rating");
            table.timestamps();

            table.unique(["item_type", "item_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("activity_comments", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("item_type").length(32);
            table.big_integer("item_id");
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("body");
            table.timestamps();

            table.index(["item_type", "item_id"]);
        })
        .await?;

    tx.schema()
        .create("wiki_subwikis", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.big_integer("group_id").default(0);
            table.big_integer("user_id").default(0);
            table.timestamps();

            table.unique(["activity_id", "group_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("wiki_pages", |table| {
            table.id();
            table.foreign_id("subwiki_id").references("wiki_subwikis").cascade_on_delete();
            table.string("title");
            table.text("body").default("");
            table.integer("version").default(0);
            table.foreign_id("locked_by_id").nullable().references("users").null_on_delete();
            table.timestamp("locked_until").nullable();
            table.foreign_id("updated_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["subwiki_id", "title"]);
        })
        .await?;

    tx.schema()
        .create("wiki_versions", |table| {
            table.id();
            table.foreign_id("page_id").references("wiki_pages").cascade_on_delete();
            table.integer("version");
            table.text("body");
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            table.string("note").nullable();
            table.timestamps();

            table.unique(["page_id", "version"]);
        })
        .await?;

    tx.schema()
        .create("choice_options", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("text");
            table.integer("max_answers").nullable();
            table.integer("position").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("choice_answers", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("option_id").references("choice_options").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["option_id", "user_id"]);
            table.index(["activity_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("feedback_questions", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("kind").length(32);
            table.text("label");
            table.jsonb("options").default("[]");
            table.boolean("required").default(false);
            table.integer("position").default(0);
            table.timestamps();
        })
        .await?;

    // Anonymous responses carry no user_id; who has responded lives only in feedback_completions...
    tx.schema()
        .create("feedback_responses", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.jsonb("answers").default("{}");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("feedback_completions", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("submissions").default(0);
            table.timestamps();

            table.unique(["activity_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("database_fields", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.string("name");
            table.string("kind").length(32);
            table.text("description").nullable();
            table.boolean("required").default(false);
            table.jsonb("options").default("[]");
            table.integer("position").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("database_entries", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.boolean("approved").default(false);
            table.jsonb("content").default("{}");
            table.timestamps();

            table.index(["activity_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("h5p_attempts", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.boolean("completed").default(false);
            table.double("score").nullable();
            table.double("max_score").nullable();
            table.double("scaled").nullable();
            table.boolean("success").nullable();
            table.integer("statements").default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.unique(["activity_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("h5p_sessions", |table| {
            table.id();
            table.foreign_id("activity_id").references("collaborative_activities").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("token_hash").length(64).unique();
            table.timestamp("expires_at");
            table.timestamps();
        })
        .await?;

    Ok(())
}
