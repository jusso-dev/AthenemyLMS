use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("course_groups", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();

            table.unique(["course_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("course_group_members", |table| {
            table.id();
            table.foreign_id("course_group_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["course_group_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("course_groupings", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();

            table.unique(["course_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("course_grouping_groups", |table| {
            table.id();
            table.foreign_id("course_grouping_id").constrained().cascade_on_delete();
            table.foreign_id("course_group_id").constrained().cascade_on_delete();

            table.unique(["course_grouping_id", "course_group_id"]);
        })
        .await?;

    tx.schema()
        .create("course_modules", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("section_id").references("course_sections").cascade_on_delete();
            table.string("kind").length(64);
            table.big_integer("ref_id").nullable();
            table.string("name").nullable();
            table.integer("position").default(0);
            table.boolean("visible").default(true);
            table.integer("indent").default(0);
            table.timestamp("available_from").nullable();
            table.timestamp("available_until").nullable();
            table.jsonb("completion").default("{}");
            table.timestamp("completion_expected_at").nullable();
            table.jsonb("restrictions").nullable();
            table.string("group_mode").nullable();
            table.timestamps();

            table.unique(["course_id", "kind", "ref_id"]);
            table.index(["section_id", "position"]);
        })
        .await?;

    tx.schema()
        .create("course_module_completions", |table| {
            table.id();
            table.foreign_id("course_module_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("state").default("incomplete");
            table.timestamp("viewed_at").nullable();
            table.timestamp("manual_completed_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.unique(["course_module_id", "user_id"]);
            table.index(["user_id", "completed_at"]);
        })
        .await?;

    tx.schema()
        .create("page_activities", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("intro").nullable();
            table.long_text("body");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("url_activities", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("intro").nullable();
            table.string("url").length(2048);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("course_completion_marks", |table| {
            table.id();
            table.foreign_id("course_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(32);
            table.foreign_id("marked_by_id").nullable().references("users").null_on_delete();
            table.timestamp("created_at").use_current();

            table.unique(["course_id", "user_id", "kind"]);
        })
        .await?;

    tx.schema()
        .alter("course_sections", |table| {
            table.jsonb("restrictions").nullable();
        })
        .await?;

    tx.schema()
        .alter("courses", |table| {
            table.string("group_mode").default("none");
            table.boolean("group_mode_forced").default(false);
            table.jsonb("completion_criteria").nullable();
        })
        .await?;

    tx.schema()
        .alter("discussion_threads", |table| {
            table
                .foreign_id("group_id")
                .nullable()
                .references("course_groups")
                .null_on_delete();
        })
        .await?;

    backfill(tx).await
}

/// Orders every existing lesson, assessment and SCORM package into the unified outline: lessons
/// keep their order, packages follow the lesson they belong to, and assessments close the section
/// they were attached to (or the course's last section)...
async fn backfill(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "WITH last_sections AS (
             SELECT DISTINCT ON (course_id) course_id, id AS section_id
             FROM course_sections ORDER BY course_id, position DESC, id DESC
         ),
         items AS (
             SELECT s.course_id, l.section_id, 'lesson' AS kind, l.id AS ref_id,
                    l.position * 2 AS sort_key, 0 AS sort_group, jsonb_build_object('mode', 'manual') AS completion
             FROM lessons l JOIN course_sections s ON s.id = l.section_id
             UNION ALL
             SELECT p.course_id, COALESCE(l.section_id, ls.section_id), 'scorm', p.id,
                    COALESCE(l.position * 2 + 1, 1000000), 1, jsonb_build_object('mode', 'automatic', 'native', true)
             FROM external_packages p
             LEFT JOIN lessons l ON l.id = p.lesson_id
             LEFT JOIN last_sections ls ON ls.course_id = p.course_id
             WHERE COALESCE(l.section_id, ls.section_id) IS NOT NULL
             UNION ALL
             SELECT a.course_id, COALESCE(a.section_id, ls.section_id), 'assessment', a.id,
                    2000000 + a.position, 2, jsonb_build_object('mode', 'automatic', 'pass', true)
             FROM assessments a
             LEFT JOIN last_sections ls ON ls.course_id = a.course_id
             WHERE COALESCE(a.section_id, ls.section_id) IS NOT NULL
         )
         INSERT INTO course_modules (course_id, section_id, kind, ref_id, position, completion, created_at, updated_at)
         SELECT course_id, section_id, kind, ref_id,
                (ROW_NUMBER() OVER (PARTITION BY section_id ORDER BY sort_key, sort_group, ref_id) - 1)::int,
                completion, now(), now()
         FROM items
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;

    Ok(())
}
