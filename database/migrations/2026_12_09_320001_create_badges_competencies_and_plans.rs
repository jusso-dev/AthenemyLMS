use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("proficiency_scales", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.string("name");
            table.jsonb("levels").default("[]");
            table.integer("default_rating");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("competency_frameworks", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("scale_id").references("proficiency_scales").restrict_on_delete();
            table.string("name");
            table.string("id_number").length(100);
            table.text("description").nullable();
            table.timestamps();

            table.unique(["organization_id", "id_number"]);
        })
        .await?;

    tx.schema()
        .create("competencies", |table| {
            table.id();
            table.foreign_id("framework_id").references("competency_frameworks").cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("competencies").cascade_on_delete();
            table.string("short_name");
            table.string("id_number").length(100);
            table.text("description").nullable();
            table.boolean("complete_when_children_proficient").default(false);
            table.integer("position").default(0);
            table.timestamps();

            table.unique(["framework_id", "id_number"]);
            table.index(["framework_id", "parent_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("course_competencies", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.string("rule_outcome").length(20).default("complete");
            table.timestamps();

            table.unique(["course_id", "competency_id"]);
        })
        .await?;

    tx.schema()
        .create("activity_competencies", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.foreign_id("assessment_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("lesson_id").nullable().constrained().cascade_on_delete();
            table.string("rule_outcome").length(20).default("complete");
            table.integer("min_score").nullable();
            table.timestamps();

            table.index(["assessment_id"]);
            table.index(["lesson_id"]);
        })
        .await?;

    tx.schema()
        .create("user_competencies", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.integer("rating").nullable();
            table.boolean("proficient").default(false);
            table.foreign_id("rated_by_id").nullable().references("users").null_on_delete();
            table.timestamp("rated_at").nullable();
            table.timestamps();

            table.unique(["user_id", "competency_id"]);
        })
        .await?;

    tx.schema()
        .create("competency_evidence", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.string("kind").length(40);
            table.foreign_id("course_id").nullable().constrained().null_on_delete();
            table.foreign_id("assessment_id").nullable().constrained().null_on_delete();
            table.foreign_id("lesson_id").nullable().constrained().null_on_delete();
            table.integer("rating").nullable();
            table.text("note").nullable();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("idempotency_key").nullable().unique();
            table.timestamp("created_at").use_current();

            table.index(["user_id", "competency_id"]);
        })
        .await?;

    tx.schema()
        .create("badge_classes", |table| {
            table.id();
            table.string("uuid").length(36).unique();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("course_id").nullable().constrained().cascade_on_delete();
            table.string("name");
            table.text("description");
            table.text("criteria_narrative").nullable();
            table.jsonb("criteria").default("[]");
            table.string("aggregation").length(10).default("all");
            table.string("image_path").nullable();
            table.string("image_type").length(40).nullable();
            table.integer("expiry_days").nullable();
            table.string("status").length(20).default("active");
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.index(["organization_id", "status"]);
            table.index(["course_id"]);
        })
        .await?;

    tx.schema()
        .create("badge_awards", |table| {
            table.id();
            table.string("uuid").length(36).unique();
            table.foreign_id("badge_class_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("method").length(20);
            table.text("reason").nullable();
            table.string("recipient_salt").length(64);
            table.string("recipient_hash").length(80);
            table.foreign_id("awarded_by_id").nullable().references("users").null_on_delete();
            table.timestamp("issued_at");
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.foreign_id("revoked_by_id").nullable().references("users").null_on_delete();
            table.text("revocation_reason").nullable();
            table.timestamps();

            table.index(["user_id", "issued_at"]);
        })
        .await?;

    // One live award per learner and badge; revoked awards stay verifiable as revoked...
    tx.query(
        "CREATE UNIQUE INDEX badge_awards_live_unique ON badge_awards (badge_class_id, user_id) WHERE revoked_at IS NULL",
    )
    .statement()
    .await?;

    tx.schema()
        .create("learning_plan_templates", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamp("due_at").nullable();
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("learning_plan_template_competencies", |table| {
            table.id();
            table.foreign_id("template_id").references("learning_plan_templates").cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.integer("position").default(0);

            table.unique(["template_id", "competency_id"]);
        })
        .await?;

    tx.schema()
        .create("learning_plan_template_cohorts", |table| {
            table.id();
            table.foreign_id("template_id").references("learning_plan_templates").cascade_on_delete();
            table.foreign_id("cohort_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["template_id", "cohort_id"]);
        })
        .await?;

    tx.schema()
        .create("learning_plans", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("template_id").nullable().references("learning_plan_templates").null_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.string("status").length(20).default("draft");
            table.timestamp("due_at").nullable();
            table.timestamp("review_requested_at").nullable();
            table.foreign_id("reviewer_id").nullable().references("users").null_on_delete();
            table.timestamp("completed_at").nullable();
            table.foreign_id("created_by_id").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["template_id", "user_id"]);
            table.index(["organization_id", "status"]);
            table.index(["user_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("learning_plan_competencies", |table| {
            table.id();
            table.foreign_id("plan_id").references("learning_plans").cascade_on_delete();
            table.foreign_id("competency_id").constrained().cascade_on_delete();
            table.integer("position").default(0);

            table.unique(["plan_id", "competency_id"]);
        })
        .await?;

    tx.schema()
        .create("learning_plan_comments", |table| {
            table.id();
            table.foreign_id("plan_id").references("learning_plans").cascade_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.text("body");
            table.timestamp("created_at").use_current();

            table.index(["plan_id", "created_at"]);
        })
        .await
}
