use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("course_templates", |table| {
            table.string("id").primary();
            table.string("category");
            table.string("title");
            table.string("slug").unique();
            table.text("summary");
            table.jsonb("lessons").default("[]");
            table.jsonb("assessment").nullable();
            table.boolean("certificates_enabled").default(true);
            table.integer("suggested_duration_minutes").default(0);
            table.integer("version").default(1);
            table.string("locale").default("en");
            table.jsonb("tags").default("[]");
            table.boolean("required_suggestion").default(true);
            table.timestamps();

            table.index(["category", "locale"]);
        })
        .await?;

    tx.schema()
        .create("course_categories", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("course_categories").null_on_delete();
            table.string("name");
            table.string("slug");
            table.text("description").nullable();
            table.integer("position").default(0);
            table.timestamps();

            table.unique(["organization_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("courses", |table| {
            table.id();
            table.foreign_id("instructor_id").references("users").cascade_on_delete();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("category_id").nullable().references("course_categories").null_on_delete();
            table.string("title");
            table.string("short_name").nullable();
            table.string("slug").unique();
            table.string("subtitle").nullable();
            table.text("description").nullable();
            table.string("thumbnail_url").length(2048).nullable();
            table.integer("price_cents").default(0);
            table.string("currency").length(3).default("usd");
            table.string("status").default("draft");
            table.string("visibility").default("public");
            table.string("format").default("topics");
            table.boolean("certificates_enabled").default(true);
            table.boolean("completion_tracking").default(true);
            table.string("level").default("Beginner");
            table.integer("duration_minutes").default(0);
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table.string("enrollment_key").nullable();
            table.boolean("self_enrollment").default(true);
            table.timestamp("published_at").nullable();
            table.timestamp("archived_at").nullable();
            table.foreign_id("archived_by_id").nullable().references("users").null_on_delete();
            table.string("source_template_id").nullable();
            table.integer("source_template_version").nullable();
            table.string("template_category").nullable();
            table.boolean("required_for_members").default(false);
            table.boolean("auto_enroll_members").default(false);
            table.boolean("auto_enroll_future_members").default(false);
            table.integer("required_due_days").nullable();
            table.timestamps();

            table.index(["instructor_id", "status"]);
            table.index(["organization_id", "status"]);
            table.index(["organization_id", "required_for_members"]);
            table.index(["source_template_id"]);
        })
        .await?;

    tx.schema()
        .create("course_lifecycle_events", |table| {
            table.id();
            table.foreign_id("course_id").nullable().constrained().null_on_delete();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("action");
            table.string("from_status").nullable();
            table.string("to_status").nullable();
            table.jsonb("metadata").nullable();
            table.timestamp("created_at").use_current();

            table.index(["course_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("course_sections", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("summary").nullable();
            table.integer("position").default(0);
            table.boolean("visible").default(true);
            table.timestamps();

            table.index(["course_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("lessons", |table| {
            table.id();
            table.foreign_id("section_id").references("course_sections").cascade_on_delete();
            table.string("title");
            table.string("slug");
            table.long_text("content").nullable();
            table.string("video_url").length(2048).nullable();
            table.string("video_provider").nullable();
            table.string("video_asset_key").nullable();
            table.string("video_mime_type").nullable();
            table.big_integer("video_bytes").nullable();
            table.integer("duration_minutes").default(0);
            table.boolean("preview").default(false);
            table.boolean("visible").default(true);
            table.integer("position").default(0);
            table.timestamp("available_from").nullable();
            table.timestamps();

            table.unique(["section_id", "slug"]);
            table.index(["section_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("lesson_resources", |table| {
            table.id();
            table.foreign_id("lesson_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("file_url").length(2048);
            table.string("file_key").nullable();
            table.string("file_type").nullable();
            table.big_integer("file_size").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("enrollments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("status").default("active");
            table.string("method").default("self");
            table.string("role").default("student");
            table.timestamp("due_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamp("last_accessed_at").nullable();
            table.timestamps();

            table.unique(["user_id", "course_id"]);
            table.index(["course_id", "status"]);
            table.index(["status", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("lesson_progress", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("lesson_id").constrained().cascade_on_delete();
            table.timestamp("completed_at").nullable();
            table.timestamp("last_seen_at").use_current();

            table.unique(["user_id", "lesson_id"]);
            table.index(["lesson_id", "completed_at"]);
        })
        .await?;

    tx.schema()
        .create("certificates", |table| {
            table.id();
            table.string("certificate_number").unique();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.timestamp("issued_at").use_current();
            table.timestamp("revoked_at").nullable();

            table.unique(["user_id", "course_id"]);
            table.index(["course_id", "issued_at"]);
        })
        .await
}
