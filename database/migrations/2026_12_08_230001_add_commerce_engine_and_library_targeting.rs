use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("coupon_redemptions", |table| {
            table.id();
            table.foreign_id("coupon_id").references("commerce_coupons").cascade_on_delete();
            table.foreign_id("payment_id").unique().constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("status").default("pending");
            table.timestamp("expires_at");
            table.timestamps();

            table.index(["status", "expires_at"]);
        })
        .await?;

    tx.schema()
        .create("affiliates", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("email").nullable();
            table.string("code").unique();
            table.integer("commission_percent").default(20);
            table.boolean("active").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("subscription_plans", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug");
            table.text("description").nullable();
            table.integer("price_cents").default(0);
            table.string("currency").length(3).default("usd");
            table.string("interval").default("month");
            table.boolean("all_courses").default(false);
            table.string("status").default("draft");
            table.timestamps();

            table.unique(["organization_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("subscription_plan_courses", |table| {
            table.id();
            table.foreign_id("subscription_plan_id").constrained().cascade_on_delete();
            table.foreign_id("course_id").constrained().cascade_on_delete();

            table.unique(["subscription_plan_id", "course_id"]);
        })
        .await?;

    tx.schema()
        .create("subscriptions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("subscription_plan_id").constrained().cascade_on_delete();
            table.string("status").default("incomplete");
            table.string("stripe_session_id").nullable().unique();
            table.string("stripe_subscription_id").nullable().unique();
            table.timestamp("current_period_end").nullable();
            table.boolean("cancel_at_period_end").default(false);
            table.timestamp("canceled_at").nullable();
            table.big_integer("stripe_event_created").default(0);
            table.foreign_id("affiliate_id").nullable().constrained().null_on_delete();
            table.timestamps();

            table.index(["user_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("course_funnels", |table| {
            table.id();
            table.foreign_id("course_id").unique().constrained().cascade_on_delete();
            table.foreign_id("bump_course_id").nullable().references("courses").null_on_delete();
            table.integer("bump_price_cents").nullable();
            table.string("bump_headline").nullable();
            table.foreign_id("upsell_course_id").nullable().references("courses").null_on_delete();
            table.integer("upsell_price_cents").nullable();
            table.string("upsell_headline").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("payments", |table| {
            table.foreign_id("subscription_id").nullable().constrained().null_on_delete();
            table.string("stripe_invoice_id").nullable().unique();
            table.foreign_id("bump_course_id").nullable().references("courses").null_on_delete();
            table.integer("bump_amount_cents").default(0);
            table.foreign_id("upsell_of_payment_id").nullable().references("payments").null_on_delete();
            table.foreign_id("affiliate_id").nullable().constrained().null_on_delete();
            table.integer("affiliate_commission_cents").default(0);
        })
        .await?;

    tx.schema()
        .alter("commerce_coupons", |table| {
            table.integer("reserved_count").default(0);
        })
        .await?;

    tx.schema()
        .alter("enrollments", |table| {
            table.timestamp("confirmation_sent_at").nullable();
            table.timestamp("progress_reset_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("organizations", |table| {
            table.boolean("enrollment_emails_enabled").default(true);
        })
        .await?;

    tx.schema()
        .alter("courses", |table| {
            table.jsonb("target_roles").default("[]");
            table.jsonb("target_cohort_ids").default("[]");
        })
        .await
}
