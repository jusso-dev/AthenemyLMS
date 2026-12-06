use laravel::model::{create, update};
use laravel::str;
use sha2::{Digest, Sha256};

use crate::models::{CalendarFeed, User};

/// Issues a new feed token for the user, replacing any previous one so old links stop working.
/// Returns the plaintext token; only its hash is stored.
pub async fn rotate(user: &User) -> laravel::Result<String> {
    let token = str::random(48);
    let token_hash = hash(&token);

    match CalendarFeed::query()
        .filter(CalendarFeed::user_id.eq(user.id))
        .first()
        .await?
    {
        Some(mut feed) => {
            update!(feed { token_hash }).await?;
        }
        None => {
            create!(CalendarFeed {
                user_id: user.id,
                token_hash
            })
            .await?;
        }
    }

    Ok(token)
}

/// The user a feed token belongs to, if it's the current one.
pub async fn owner(token: &str) -> laravel::Result<Option<User>> {
    let Some(feed) = CalendarFeed::query()
        .filter(CalendarFeed::token_hash.eq(hash(token)))
        .first()
        .await?
    else {
        return Ok(None);
    };

    User::find(feed.user_id).await
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
