use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizations", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.string("support_email").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("organization_memberships", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").default("member");
            table.big_integer("custom_role_id").nullable();
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
            table.index(["user_id", "role"]);
        })
        .await?;

    tx.schema()
        .create("organization_invitations", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("email");
            table.string("role").default("member");
            table.string("token").unique();
            table.string("status").default("pending");
            table.foreign_id("invited_by_id").references("users").cascade_on_delete();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table.timestamps();

            table.index(["organization_id", "status"]);
            table.index(["email", "status"]);
        })
        .await?;

    tx.schema()
        .create("organization_assets", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("uploaded_by_id").references("users").cascade_on_delete();
            table.string("kind").default("image");
            table.string("storage_key");
            table.string("url").length(2048);
            table.string("filename");
            table.string("mime_type");
            table.big_integer("size_bytes").nullable();
            table.integer("width").nullable();
            table.integer("height").nullable();
            table.string("alt_text").nullable();
            table.string("caption").nullable();
            table.jsonb("tags").default("[]");
            table.text("usage_notes").nullable();
            table.timestamps();

            table.index(["organization_id", "kind", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("organization_portals", |table| {
            table.id();
            table.foreign_id("organization_id").unique().constrained().cascade_on_delete();
            table.string("status").default("draft");
            table.string("logo_url").length(2048).nullable();
            table.string("primary_color").default("#071A3D");
            table.string("accent_color").default("#D4AF37");
            table.string("font_family").default("sans");
            table.string("button_style").default("rounded");
            table.string("theme_mode").default("system");
            table.jsonb("nav_links").default("[]");
            table.jsonb("footer_links").default("[]");
            table.jsonb("published_theme").nullable();
            table.string("custom_domain").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("portal_pages", |table| {
            table.id();
            table.foreign_id("portal_id").references("organization_portals").cascade_on_delete();
            table.string("type");
            table.string("slug");
            table.string("title");
            table.string("seo_title").nullable();
            table.text("seo_description").nullable();
            table.string("status").default("draft");
            table.string("published_title").nullable();
            table.string("published_seo_title").nullable();
            table.text("published_seo_description").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.unique(["portal_id", "type"]);
            table.unique(["portal_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("portal_blocks", |table| {
            table.id();
            table.foreign_id("page_id").references("portal_pages").cascade_on_delete();
            table.string("type");
            table.integer("position").default(0);
            table.jsonb("config").default("{}");
            table.jsonb("published_config").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["page_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("custom_organization_roles", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.jsonb("capabilities").default("[]");
            table.timestamps();

            table.unique(["organization_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("organization_privacy_settings", |table| {
            table.id();
            table.foreign_id("organization_id").unique().constrained().cascade_on_delete();
            table.boolean("allow_public_catalog").default(true);
            table.boolean("allow_public_certificates").default(true);
            table.boolean("require_mfa_for_admins").default(false);
            table.integer("data_retention_days").nullable();
            table.boolean("export_training_records_enabled").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("organization_id").nullable().constrained().null_on_delete();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("action");
            table.string("entity_type");
            table.string("entity_id").nullable();
            table.string("severity").default("info");
            table.jsonb("metadata").nullable();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.timestamp("created_at").use_current();

            table.index(["organization_id", "created_at"]);
            table.index(["actor_id", "created_at"]);
            table.index(["entity_type", "entity_id"]);
        })
        .await
}
