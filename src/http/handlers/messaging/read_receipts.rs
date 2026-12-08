use laravel::prelude::*;

use super::authorize_participant;
use crate::actions::messaging;
use crate::models::{Conversation, User};

pub async fn store(Authenticated(user): Authenticated<User>, conversation: Conversation) -> laravel::Result<Redirect> {
    authorize_participant(&user, &conversation).await?;
    messaging::mark_read(conversation.id, user.id).await?;

    Ok(Redirect::back())
}
