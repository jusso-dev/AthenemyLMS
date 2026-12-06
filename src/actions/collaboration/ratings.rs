//! Ratings (1–5) and comments on glossary and database entries. A learner's grade in a rated
//! activity is the average rating their approved entries received.

use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use serde::Serialize;

use crate::models::{ActivityComment, CollaborativeActivity};

pub const MAX_RATING: i32 = 5;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Aggregate {
    pub average: f64,
    pub count: i64,
}

/// Saves (or replaces) a member's rating of an entry.
pub async fn rate(
    activity: &CollaborativeActivity,
    item_type: &str,
    item_id: i64,
    user_id: i64,
    rating: i32,
) -> laravel::Result<()> {
    let rating = rating.clamp(1, MAX_RATING);
    let (activity_id, now) = (activity.id, laravel::now().timestamp());
    db::query!(
        "INSERT INTO activity_ratings (activity_id, item_type, item_id, user_id, rating, created_at, updated_at)
         VALUES ({activity_id}, {item_type}, {item_id}, {user_id}, {rating}, {now}, {now})
         ON CONFLICT (item_type, item_id, user_id) DO UPDATE SET rating = EXCLUDED.rating, updated_at = EXCLUDED.updated_at"
    )
    .statement()
    .await?;
    Ok(())
}

pub async fn aggregates(item_type: &str, item_ids: &[i64]) -> laravel::Result<HashMap<i64, Aggregate>> {
    if item_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = db::query!(
        "SELECT item_id, AVG(rating)::float8 AS average, COUNT(*) AS count FROM activity_ratings
         WHERE item_type = {item_type} AND item_id IN ({...item_ids}) GROUP BY item_id"
    )
    .select()
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get("item_id")?,
                Aggregate {
                    average: row.try_get("average")?,
                    count: row.try_get("count")?,
                },
            ))
        })
        .collect()
}

pub async fn mine(item_type: &str, item_ids: &[i64], user_id: i64) -> laravel::Result<HashMap<i64, i32>> {
    if item_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = db::query!(
        "SELECT item_id, rating FROM activity_ratings
         WHERE item_type = {item_type} AND item_id IN ({...item_ids}) AND user_id = {user_id}"
    )
    .select()
    .await?;
    rows.into_iter()
        .map(|row| Ok((row.try_get("item_id")?, row.try_get("rating")?)))
        .collect()
}

/// The average rating each author's approved entries received, as a 0–100 grade.
pub async fn author_grade(
    activity: &CollaborativeActivity,
    item_type: &str,
    author_id: i64,
) -> laravel::Result<Option<f64>> {
    let activity_id = activity.id;
    let average = match item_type {
        "glossary_entry" => db::query!(
            "SELECT AVG(r.rating)::float8 FROM activity_ratings r JOIN glossary_entries e ON e.id = r.item_id
             WHERE r.item_type = 'glossary_entry' AND e.activity_id = {activity_id} AND e.author_id = {author_id} AND e.approved"
        )
        .scalar::<Option<f64>>()
        .await?
        .flatten(),
        _ => db::query!(
            "SELECT AVG(r.rating)::float8 FROM activity_ratings r JOIN database_entries e ON e.id = r.item_id
             WHERE r.item_type = 'database_entry' AND e.activity_id = {activity_id} AND e.user_id = {author_id} AND e.approved"
        )
        .scalar::<Option<f64>>()
        .await?
        .flatten(),
    };
    Ok(average.map(|average| average / f64::from(MAX_RATING) * 100.0))
}

pub async fn comment(
    activity: &CollaborativeActivity,
    item_type: &str,
    item_id: i64,
    user_id: i64,
    body: &str,
) -> laravel::Result<ActivityComment> {
    create!(ActivityComment {
        activity_id: activity.id,
        item_type,
        item_id,
        user_id,
        body: body.trim(),
    })
    .await
}

pub async fn comments(item_type: &str, item_ids: &[i64]) -> laravel::Result<Vec<ActivityComment>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }
    ActivityComment::query()
        .filter(ActivityComment::item_type.eq(item_type) & ActivityComment::item_id.is_in(item_ids.to_vec()))
        .order_by(ActivityComment::id)
        .get()
        .await
}
