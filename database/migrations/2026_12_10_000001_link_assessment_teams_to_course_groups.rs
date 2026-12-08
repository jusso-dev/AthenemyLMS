use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("assessment_teams", |table| {
            table.foreign_id("course_group_id").nullable().references("course_groups").null_on_delete();
        })
        .await
}
