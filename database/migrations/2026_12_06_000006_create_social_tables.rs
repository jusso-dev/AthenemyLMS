use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cohorts", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("name");
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table.integer("capacity").nullable();
            table.string("status").default("draft");
            table.timestamps();

            table.index(["course_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("cohort_memberships", |table| {
            table.id();
            table.foreign_id("cohort_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["cohort_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("discussion_threads", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("lesson_id").nullable().constrained().null_on_delete();
            table.foreign_id("cohort_id").nullable().constrained().null_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.string("title");
            table.boolean("pinned").default(false);
            table.boolean("locked").default(false);
            table.timestamp("last_post_at").nullable();
            table.timestamps();

            table.index(["course_id", "pinned", "last_post_at"]);
        })
        .await?;

    tx.schema()
        .create("discussion_posts", |table| {
            table.id();
            table.foreign_id("discussion_thread_id").constrained().cascade_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("discussion_posts").null_on_delete();
            table.text("body");
            table.string("status").default("visible");
            table.boolean("is_answer").default(false);
            table.timestamps();

            table.index(["discussion_thread_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("live_sessions", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("cohort_id").nullable().constrained().null_on_delete();
            table.foreign_id("instructor_id").nullable().references("users").null_on_delete();
            table.string("title");
            table.string("provider_url").length(2048);
            table.timestamp("starts_at");
            table.integer("duration_minutes").default(60);
            table.string("recording_url").length(2048).nullable();
            table.string("status").default("scheduled");
            table.timestamps();

            table.index(["course_id", "starts_at"]);
        })
        .await
}
