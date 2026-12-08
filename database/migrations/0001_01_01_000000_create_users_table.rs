use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.remember_token();
            table.string("role").default("student");
            table.string("image_url").nullable();
            table.text("bio").nullable();
            table.string("website_url").nullable();
            table.string("stripe_customer_id").nullable().unique();
            table.string("timezone").default("UTC");
            table.timestamp("suspended_at").nullable();
            table.timestamp("last_seen_at").nullable();
            table.timestamps();

            table.index(["role"]);
        })
        .await?;

    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
