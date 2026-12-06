use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    messaging(tx).await?;
    lti(tx).await?;
    operations(tx).await?;

    tx.schema()
        .alter("users", |table| {
            table.string("locale").length(12).nullable();
        })
        .await?;

    tx.schema()
        .alter("organizations", |table| {
            table.string("default_locale").length(12).nullable();
        })
        .await
}

async fn messaging(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.string("kind").length(16).default("direct");
            table.string("title").nullable();
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamp("last_message_at").nullable();
            table.timestamps();

            table.index(["last_message_at"]);
        })
        .await?;

    tx.schema()
        .create("conversation_participants", |table| {
            table.id();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("last_read_at").nullable();
            table.timestamp("digested_at").nullable();
            table.timestamp("left_at").nullable();
            table.timestamps();

            table.unique(["conversation_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("messages", |table| {
            table.id();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("body");
            table.timestamps();

            table.index(["conversation_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("user_blocks", |table| {
            table.id();
            table.foreign_id("blocker_id").references("users").cascade_on_delete();
            table.foreign_id("blocked_id").references("users").cascade_on_delete();
            table.timestamp("created_at").use_current();

            table.unique(["blocker_id", "blocked_id"]);
        })
        .await?;

    tx.schema()
        .create("message_reports", |table| {
            table.id();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            table.foreign_id("reporter_id").references("users").cascade_on_delete();
            table.foreign_id("reported_user_id").nullable().references("users").null_on_delete();
            table.text("reason");
            table.string("status").length(16).default("open");
            table.foreign_id("resolved_by_id").nullable().references("users").null_on_delete();
            table.timestamp("resolved_at").nullable();
            table.timestamps();

            table.index(["status", "created_at"]);
        })
        .await
}

async fn lti(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("lti_platform_keys", |table| {
            table.id();
            table.string("kid").unique();
            table.text("private_key");
            table.jsonb("public_jwk");
            table.boolean("active").default(true);
            table.timestamp("retired_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("lti_tools", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.string("name");
            table.string("client_id").unique();
            table.string("issuer").length(512);
            table.string("jwks_url").length(2048);
            table.string("login_url").length(2048);
            table.string("launch_url").length(2048);
            table.string("deep_link_url").length(2048).nullable();
            table.string("deployment_id");
            table.jsonb("services").default("[]");
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("lti_links", |table| {
            table.id();
            table.foreign_id("lti_tool_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("section_id").nullable().references("course_sections").null_on_delete();
            table.integer("position").default(0);
            table.string("title");
            table.text("description").nullable();
            table.string("url").length(2048).nullable();
            table.jsonb("custom").default("{}");
            table.string("resource_link_id").unique();
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.index(["course_id", "section_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("lti_launches", |table| {
            table.id();
            table.foreign_id("lti_tool_id").constrained().cascade_on_delete();
            table.foreign_id("lti_link_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("message_type").length(64);
            table.string("message_hint").unique();
            table.string("nonce").nullable();
            table.timestamp("consumed_at").nullable();
            table.timestamp("expires_at");
            table.timestamp("created_at").use_current();
        })
        .await?;

    tx.schema()
        .create("lti_access_tokens", |table| {
            table.id();
            table.foreign_id("lti_tool_id").constrained().cascade_on_delete();
            table.string("token_hash").unique();
            table.jsonb("scopes").default("[]");
            table.timestamp("expires_at");
            table.timestamp("created_at").use_current();
        })
        .await?;

    tx.schema()
        .create("lti_line_items", |table| {
            table.id();
            table.foreign_id("lti_tool_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("lti_link_id").nullable().constrained().null_on_delete();
            table.foreign_id("assessment_id").constrained().cascade_on_delete();
            table.string("label");
            table.double("score_maximum");
            table.string("resource_id").nullable();
            table.string("tag").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("lti_scores", |table| {
            table.id();
            table.foreign_id("lti_line_item_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.double("score_given").nullable();
            table.double("score_maximum").nullable();
            table.string("activity_progress").length(32);
            table.string("grading_progress").length(32);
            table.text("comment").nullable();
            table.timestamps();

            table.unique(["lti_line_item_id", "user_id"]);
        })
        .await
}

async fn operations(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bulk_imports", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.string("filename");
            table.string("storage_path").length(512);
            table.string("status").length(16).default("previewed");
            table.integer("total_rows").default(0);
            table.integer("processed_rows").default(0);
            table.integer("created_count").default(0);
            table.integer("updated_count").default(0);
            table.integer("error_count").default(0);
            table.jsonb("errors").default("[]");
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("course_backups", |table| {
            table.id();
            table.foreign_id("course_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.string("status").length(16).default("pending");
            table.boolean("include_user_data").default(false);
            table.string("filename");
            table.string("storage_path").length(512).nullable();
            table.big_integer("size_bytes").nullable();
            table.jsonb("report").default("{}");
            table.text("error").nullable();
            table.timestamps();

            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("request_logs", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("method").length(10);
            table.string("path").length(512);
            table.integer("status");
            table.integer("duration_ms");
            table.string("ip_address").length(64).nullable();
            table.timestamp("created_at").use_current();

            table.index(["created_at"]);
            table.index(["user_id", "created_at"]);
        })
        .await
}
