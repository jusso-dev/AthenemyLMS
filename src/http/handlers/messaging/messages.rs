use laravel::prelude::*;

use super::authorize_participant;
use crate::actions::messaging;
use crate::models::{Conversation, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMessage {
    #[validate(required, max_length(5000))]
    body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut conversation: Conversation,
    Valid(form): Valid<NewMessage>,
) -> laravel::Result<Redirect> {
    authorize_participant(&user, &conversation).await?;
    laravel::abort_unless(messaging::can_post(&conversation, &user).await?, 403)?;

    messaging::send(&mut conversation, &user, &form.body).await?;

    Ok(Redirect::to(format!("/dashboard/messages/{}", conversation.id)))
}
