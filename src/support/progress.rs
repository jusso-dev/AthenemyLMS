use laravel::db;

/// Percentage of visible lessons the learner has completed in a course.
pub async fn percent_complete(user_id: i64, course_id: i64) -> laravel::Result<u8> {
    let (total, done) = lesson_counts(user_id, course_id).await?;

    Ok(if total == 0 {
        0
    } else {
        ((done * 100) / total).min(100) as u8
    })
}

pub async fn lesson_counts(user_id: i64, course_id: i64) -> laravel::Result<(i64, i64)> {
    let row = db::query!(
        "SELECT COUNT(l.id) AS total, COUNT(lp.completed_at) AS done
         FROM lessons l
         JOIN course_sections s ON s.id = l.section_id
         LEFT JOIN lesson_progress lp ON lp.lesson_id = l.id AND lp.user_id = {user_id}
         WHERE s.course_id = {course_id} AND l.visible AND s.visible
           AND NOT EXISTS (SELECT 1 FROM course_modules m
                           WHERE m.kind = 'lesson' AND m.ref_id = l.id AND m.completion->>'mode' = 'none')"
    )
    .select_one()
    .await?;

    Ok(match row {
        Some(row) => (row.try_get("total")?, row.try_get("done")?),
        None => (0, 0),
    })
}
