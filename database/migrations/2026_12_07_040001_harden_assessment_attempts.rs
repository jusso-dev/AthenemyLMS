use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("assessment_attempts", |table| {
            table.jsonb("answers").default("{}");
        })
        .await?;

    tx.schema()
        .alter("assessment_submissions", |table| {
            table.jsonb("question_scores").default("{}");

            table
                .unique(["assessment_id", "user_id", "attempt_number"])
                .name("assessment_submissions_attempt_unique");
            table.index(["assessment_id", "status"]);
        })
        .await?;

    // One unsubmitted attempt per learner, so concurrent starts converge on the same row...
    tx.query(
        "CREATE UNIQUE INDEX assessment_attempts_open_unique ON assessment_attempts (assessment_id, user_id) WHERE submitted_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
