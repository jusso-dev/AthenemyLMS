use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").nullable().constrained().cascade_on_delete();
            table.big_integer("bundle_id").nullable();
            table.big_integer("coupon_id").nullable();
            table.string("stripe_session_id").nullable().unique();
            table.string("stripe_payment_id").nullable().index();
            table.integer("amount_cents");
            table.integer("discount_cents").default(0);
            table.integer("refunded_amount_cents").default(0);
            table.string("currency").length(3).default("usd");
            table.string("status").default("pending");
            table.string("stripe_dispute_id").nullable();
            table.string("dispute_status").nullable();
            table.big_integer("dispute_event_created").default(0);
            table.string("suspended_enrollment_status").nullable();
            table.jsonb("raw_event").nullable();
            table.timestamp("receipt_sent_at").nullable();
            table.timestamp("enrollment_email_sent_at").nullable();
            table.timestamps();

            table.index(["course_id", "status", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("course_bundles", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug");
            table.text("description").nullable();
            table.integer("price_cents").default(0);
            table.string("currency").length(3).default("usd");
            table.string("status").default("draft");
            table.timestamps();

            table.unique(["organization_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("course_bundle_items", |table| {
            table.id();
            table.foreign_id("course_bundle_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.integer("position").default(0);

            table.unique(["course_bundle_id", "course_id"]);
        })
        .await?;

    tx.schema()
        .create("commerce_coupons", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("code");
            table.string("discount_type");
            table.integer("percent_off").nullable();
            table.integer("amount_off_cents").nullable();
            table.string("currency").length(3).default("usd");
            table.boolean("active").default(true);
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table.integer("max_redemptions").nullable();
            table.integer("redemption_count").default(0);
            table.timestamps();

            table.unique(["organization_id", "code"]);
        })
        .await
}
