use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_request_logs", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("api_key_id").nullable().constrained().null_on_delete();
            table.string("method").length(10);
            table.string("path").length(512);
            table.integer("status");
            table.integer("duration_ms");
            table.string("request_id").nullable();
            table.boolean("idempotent_replay").default(false);
            table.timestamp("created_at").use_current();

            table.index(["organization_id", "created_at"]);
            table.index(["created_at"]);
        })
        .await?;

    tx.schema()
        .create("api_idempotency_keys", |table| {
            table.id();
            table.foreign_id("api_key_id").constrained().cascade_on_delete();
            table.string("key");
            table.string("method").length(10);
            table.string("path").length(512);
            table.string("request_hash");
            table.integer("status").nullable();
            table.text("response_body").nullable();
            table.timestamp("expires_at");
            table.timestamp("created_at").use_current();

            table.unique(["api_key_id", "key"]);
            table.index(["expires_at"]);
        })
        .await?;

    tx.schema()
        .create("notification_preferences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("category");
            table.boolean("email").default(true);
            table.boolean("in_app").default(true);
            table.timestamps();

            table.unique(["user_id", "category"]);
        })
        .await
}
