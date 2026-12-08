use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("api_keys", |table| {
            table.integer("rate_limit_per_minute").default(120);
        })
        .await?;

    tx.schema()
        .alter("webhook_endpoints", |table| {
            table.string("description").nullable();
            table.string("secret_hint").nullable();
        })
        .await?;

    tx.schema()
        .alter("webhook_deliveries", |table| {
            table.foreign_id("learning_event_id").nullable().constrained().null_on_delete();
            table.timestamp("delivered_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("webhook_delivery_attempts", |table| {
            table.big_integer("signed_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("automation_runs", |table| {
            table.timestamp("next_retry_at").nullable();
            table.timestamp("finished_at").nullable();

            table.index(["status", "next_retry_at"]);
        })
        .await
}
