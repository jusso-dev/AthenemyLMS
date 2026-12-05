use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_keys", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("key_prefix").index();
            table.string("key_hash").unique();
            table.jsonb("scopes").default("[]");
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index(["organization_id", "revoked_at"]);
        })
        .await?;

    tx.schema()
        .create("webhook_endpoints", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("url").length(2048);
            table.text("signing_secret");
            table.jsonb("event_types").default("[]");
            table.boolean("active").default(true);
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamp("last_delivery_at").nullable();
            table.timestamps();

            table.index(["organization_id", "active"]);
        })
        .await?;

    tx.schema()
        .create("webhook_deliveries", |table| {
            table.id();
            table.foreign_id("webhook_endpoint_id").constrained().cascade_on_delete();
            table.string("event_type");
            table.string("event_key");
            table.jsonb("payload");
            table.string("status").default("pending");
            table.integer("status_code").nullable();
            table.text("response_summary").nullable();
            table.integer("attempts").default(0);
            table.integer("duration_ms").nullable();
            table.timestamp("next_retry_at").nullable();
            table.timestamps();

            table.unique(["webhook_endpoint_id", "event_key"]);
            table.index(["status", "next_retry_at"]);
        })
        .await?;

    tx.schema()
        .create("webhook_delivery_attempts", |table| {
            table.id();
            table.foreign_id("webhook_delivery_id").constrained().cascade_on_delete();
            table.integer("attempt");
            table.integer("status_code").nullable();
            table.text("error").nullable();
            table.integer("duration_ms").nullable();
            table.timestamp("created_at").use_current();

            table.unique(["webhook_delivery_id", "attempt"]);
        })
        .await?;

    tx.schema()
        .create("learning_events", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.foreign_id("course_id").nullable().constrained().null_on_delete();
            table.string("type");
            table.jsonb("payload").default("{}");
            table.string("idempotency_key").nullable();
            table.timestamp("dispatched_at").nullable();
            table.timestamp("created_at").use_current();

            table.unique(["organization_id", "idempotency_key"]);
            table.index(["organization_id", "type", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["dispatched_at", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("automation_rules", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("event_type");
            table.string("action_type");
            table.boolean("enabled").default(true);
            table.jsonb("config").default("{}");
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.index(["organization_id", "enabled", "event_type"]);
        })
        .await?;

    tx.schema()
        .create("automation_runs", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("automation_rule_id").nullable().constrained().null_on_delete();
            table.foreign_id("learning_event_id").nullable().constrained().null_on_delete();
            table.string("status").default("pending");
            table.integer("attempts").default(0);
            table.text("error").nullable();
            table.jsonb("metadata").nullable();
            table.timestamps();

            table.unique(["automation_rule_id", "learning_event_id"]);
            table.index(["organization_id", "status", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("notification_deliveries", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("automation_run_id").nullable().constrained().null_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("channel");
            table.string("recipient");
            table.string("template");
            table.string("subject").nullable();
            table.string("status").default("pending");
            table.text("error").nullable();
            table.jsonb("metadata").nullable();
            table.string("idempotency_key").nullable().unique();
            table.timestamp("read_at").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamps();

            table.index(["organization_id", "status", "created_at"]);
            table.index(["user_id", "read_at"]);
        })
        .await?;

    tx.schema()
        .create("external_packages", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("lesson_id").nullable().constrained().null_on_delete();
            table.foreign_id("uploaded_by_id").references("users").cascade_on_delete();
            table.string("type").default("scorm_12");
            table.string("status").default("ready");
            table.string("title");
            table.string("identifier").nullable();
            table.string("version").nullable();
            table.string("storage_key").nullable();
            table.string("launch_path").nullable();
            table.jsonb("manifest").nullable();
            table.text("validation_log").nullable();
            table.timestamps();

            table.index(["course_id", "type", "status"]);
        })
        .await?;

    tx.schema()
        .create("external_package_attempts", |table| {
            table.id();
            table.foreign_id("external_package_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("completion_status").default("unknown");
            table.string("success_status").nullable();
            table.double("score_raw").nullable();
            table.double("score_scaled").nullable();
            table.integer("total_time_seconds").default(0);
            table.text("suspend_data").nullable();
            table.string("lesson_location").nullable();
            table.jsonb("cmi").default("{}");
            table.timestamps();

            table.unique(["external_package_id", "user_id"]);
            table.index(["course_id", "completion_status"]);
        })
        .await?;

    tx.schema()
        .create("external_package_sessions", |table| {
            table.id();
            table.foreign_id("external_package_attempt_id").constrained().cascade_on_delete();
            table.string("token_hash").unique();
            table.timestamp("expires_at").index();
            table.integer("sequence").default(0);
            table.integer("session_time_seconds").default(0);
            table.timestamp("created_at").use_current();
        })
        .await
}
