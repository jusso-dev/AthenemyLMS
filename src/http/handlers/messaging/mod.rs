pub mod blocks;
pub mod conversations;
pub mod messages;
pub mod read_receipts;
pub mod reports;

use crate::actions::messaging;
use crate::models::{Conversation, ConversationParticipant, User};

/// Only current participants may see a conversation; everyone else gets a 404.
async fn authorize_participant(user: &User, conversation: &Conversation) -> laravel::Result<ConversationParticipant> {
    messaging::participant(conversation.id, user.id)
        .await?
        .ok_or_else(|| laravel::abort(404))
}
