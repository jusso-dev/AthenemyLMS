use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use super::authorize_participant;
use crate::actions::messaging::{self, Contact, MAX_GROUP_SIZE};
use crate::models::{Conversation, ConversationParticipant, Message, User};

#[derive(Serialize)]
struct ConversationSummary {
    id: i64,
    kind: String,
    title: String,
    participants: Vec<Contact>,
    last_message: Option<String>,
    last_message_at: Option<Timestamp>,
    unread: i64,
}

#[derive(Serialize)]
struct MessageView {
    id: i64,
    body: String,
    sender: Contact,
    mine: bool,
    created_at: Timestamp,
}

#[laravel::query]
pub struct ContactSearch {
    #[validate(max_length(100))]
    search: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ContactSearch>,
) -> laravel::Result<Page> {
    let conversations = summaries(&user).await?;
    let contacts = messaging::contacts(&user, filters.search.as_deref()).await?;
    let blocked = blocked_contacts(&user).await?;

    Ok(inertia::render(
        "messaging/Index",
        props! { conversations, contacts, blocked, search => filters.search, active => Option::<i64>::None, messages => Vec::<serde_json::Value>::new() },
    ))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Query(filters): Query<ContactSearch>,
) -> laravel::Result<Page> {
    authorize_participant(&user, &conversation).await?;
    messaging::mark_read(conversation.id, user.id).await?;

    let mut recent = Message::query()
        .filter(Message::conversation_id.eq(conversation.id))
        .with(Message::user)
        .order_by(Message::id.desc())
        .limit(200)
        .get()
        .await?;
    recent.reverse();
    let messages: Vec<MessageView> = recent
        .iter()
        .map(|message| MessageView {
            id: message.id,
            body: message.body.clone(),
            sender: messaging::contact(&message.user),
            mine: message.user_id == user.id,
            created_at: message.created_at,
        })
        .collect();

    let can_post = messaging::can_post(&conversation, &user).await?;
    let conversations = summaries(&user).await?;
    let contacts = messaging::contacts(&user, filters.search.as_deref()).await?;
    let blocked = blocked_contacts(&user).await?;
    let unread_messages = messaging::unread_count(user.id).await?;

    Ok(inertia::render(
        "messaging/Index",
        props! {
            conversations,
            contacts,
            blocked,
            search => filters.search,
            active => Some(conversation.id),
            messages,
            can_post,
            unread_messages,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StartConversation {
    #[serde(default)]
    #[validate(bail, min_items(1), max_items(50), each(min_value(1)))]
    user_ids: Vec<i64>,
    #[validate(max_length(120))]
    title: Option<String>,
}

/// One person starts (or reopens) a direct conversation; several start a group.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StartConversation>,
) -> laravel::Result<Redirect> {
    let mut ids = form.user_ids.clone();
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|id| *id != user.id);
    if ids.is_empty() || ids.len() > MAX_GROUP_SIZE {
        invalid!(user_ids => "Choose at least one person to message.");
    }
    for id in &ids {
        if !messaging::can_message(&user, *id).await? {
            invalid!(user_ids => "You can only message people who share a course or organisation with you.");
        }
    }

    let conversation = match ids.as_slice() {
        [only] => messaging::direct(&user, *only).await?,
        many => {
            let title = form.title.as_deref().map(str::trim).filter(|title| !title.is_empty());
            let Some(title) = title else {
                invalid!(title => "Give the group conversation a name.");
            };
            messaging::group(&user, title, many).await?
        }
    };

    Ok(Redirect::to(format!("/dashboard/messages/{}", conversation.id)))
}

/// Leaving a group conversation hides it; a direct conversation can't be left, only blocked.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
) -> laravel::Result<Redirect> {
    let participant = authorize_participant(&user, &conversation).await?;
    laravel::abort_unless(conversation.is_group(), 422)?;

    let now = laravel::now().timestamp();
    laravel::model::update!(ConversationParticipant::query().filter(ConversationParticipant::id.eq(participant.id)) {
        left_at: Some(now),
    })
    .await?;

    Ok(Redirect::to("/dashboard/messages").with("status", "You left the conversation."))
}

async fn summaries(user: &User) -> laravel::Result<Vec<ConversationSummary>> {
    let user_id = user.id;
    let ids: Vec<i64> = ConversationParticipant::query()
        .filter(ConversationParticipant::user_id.eq(user_id) & ConversationParticipant::left_at.is_null())
        .pluck(ConversationParticipant::conversation_id)
        .await?;
    let conversations = Conversation::query()
        .filter(Conversation::id.is_in(ids))
        .order_by(Conversation::last_message_at.desc())
        .order_by(Conversation::id.desc())
        .limit(100)
        .get()
        .await?;

    let mut summaries = Vec::with_capacity(conversations.len());
    for conversation in conversations {
        let participants: Vec<Contact> = ConversationParticipant::query()
            .filter(ConversationParticipant::conversation_id.eq(conversation.id))
            .filter(ConversationParticipant::left_at.is_null())
            .with(ConversationParticipant::user)
            .get()
            .await?
            .iter()
            .filter(|participant| participant.user_id != user_id)
            .map(|participant| messaging::contact(&participant.user))
            .collect();
        let last_message = Message::query()
            .filter(Message::conversation_id.eq(conversation.id))
            .order_by(Message::id.desc())
            .value(Message::body)
            .await?;
        let conversation_id = conversation.id;
        let unread = db::query!(
            "SELECT COUNT(*) FROM messages m
               JOIN conversation_participants p ON p.conversation_id = m.conversation_id AND p.user_id = {user_id}
              WHERE m.conversation_id = {conversation_id} AND m.user_id <> {user_id}
                AND (p.last_read_at IS NULL OR m.created_at > p.last_read_at)"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        let title = match &conversation.title {
            Some(title) if conversation.is_group() => title.clone(),
            _ => participants
                .iter()
                .map(|participant| participant.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
        };

        summaries.push(ConversationSummary {
            id: conversation.id,
            kind: conversation.kind.clone(),
            title,
            participants,
            last_message: last_message.map(|body| body.chars().take(80).collect()),
            last_message_at: conversation.last_message_at,
            unread,
        });
    }

    Ok(summaries)
}

async fn blocked_contacts(user: &User) -> laravel::Result<Vec<Contact>> {
    let ids = messaging::blocked_by(user.id).await?;
    Ok(User::query()
        .filter(User::id.is_in(ids))
        .order_by(User::name)
        .get()
        .await?
        .iter()
        .map(messaging::contact)
        .collect())
}
