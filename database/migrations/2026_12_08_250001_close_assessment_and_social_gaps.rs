use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("assessment_attempts", |table| {
            table.jsonb("question_snapshot").nullable();
            table.boolean("is_preview").default(false);
        })
        .await?;

    tx.schema()
        .alter("assessment_submissions", |table| {
            table.boolean("is_preview").default(false);
        })
        .await?;

    tx.schema()
        .alter("discussion_threads", |table| {
            table.index(["course_id", "cohort_id"]);
        })
        .await?;

    tx.schema()
        .create("grade_categories", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("name");
            table.integer("weight").default(0);
            table.integer("position").default(0);
            table.timestamps();

            table.index(["course_id", "position"]);
        })
        .await?;

    tx.schema()
        .alter("assessments", |table| {
            table
                .foreign_id("grade_category_id")
                .nullable()
                .references("grade_categories")
                .null_on_delete();
        })
        .await?;

    tx.schema()
        .create("grade_letters", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("letter").length(16);
            table.integer("min_score");
            table.timestamps();

            table.unique(["course_id", "letter"]);
        })
        .await?;

    tx.schema()
        .create("calendar_feeds", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("token_hash").unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("discussion_subscriptions", |table| {
            table.id();
            table.foreign_id("discussion_thread_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["discussion_thread_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("discussion_reads", |table| {
            table.id();
            table.foreign_id("discussion_thread_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("last_read_at");

            table.unique(["discussion_thread_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("live_session_attendances", |table| {
            table.id();
            table.foreign_id("live_session_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("joined_at").nullable();
            table.boolean("attended").default(false);
            table.foreign_id("marked_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["live_session_id", "user_id"]);
        })
        .await
}
