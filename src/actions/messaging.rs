use std::collections::HashSet;

use laravel::broadcast;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::automations::preferences::{self, Channel};
use crate::actions::events::{self, NewEvent};
use crate::models::{Conversation, ConversationParticipant, Message, User, UserBlock};

pub const MAX_GROUP_SIZE: usize = 50;
pub const CATEGORY: &str = "messages";

#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub image_url: Option<String>,
}

/// People the user may message: anyone sharing an active course enrolment, teaching a course
/// they take (or taking one they teach), or a fellow organisation member. Site admins may
/// message anyone. Blocks in either direction remove a contact.
pub async fn contact_ids(user: &User) -> laravel::Result<HashSet<i64>> {
    let id = user.id;
    let rows = db::query!(
        "SELECT DISTINCT other.user_id AS id FROM enrollments mine
           JOIN enrollments other ON other.course_id = mine.course_id
          WHERE mine.user_id = {id} AND mine.status IN ('active', 'completed')
            AND other.status IN ('active', 'completed')
         UNION
         SELECT c.instructor_id FROM enrollments e JOIN courses c ON c.id = e.course_id
          WHERE e.user_id = {id} AND e.status IN ('active', 'completed')
         UNION
         SELECT e.user_id FROM courses c JOIN enrollments e ON e.course_id = c.id
          WHERE c.instructor_id = {id} AND e.status IN ('active', 'completed')
         UNION
         SELECT other.user_id FROM organization_memberships mine
           JOIN organization_memberships other ON other.organization_id = mine.organization_id
          WHERE mine.user_id = {id}"
    )
    .select()
    .await?;

    let mut ids: HashSet<i64> = rows.iter().filter_map(|row| row.try_get::<i64>("id").ok()).collect();
    ids.remove(&user.id);

    for blocked in blocked_either_way(user.id).await? {
        ids.remove(&blocked);
    }

    Ok(ids)
}

pub async fn can_message(user: &User, other_id: i64) -> laravel::Result<bool> {
    if other_id == user.id {
        return Ok(false);
    }
    if blocked_either_way(user.id).await?.contains(&other_id) {
        return Ok(false);
    }

    Ok(user.is_admin() || contact_ids(user).await?.contains(&other_id))
}

pub async fn contacts(user: &User, search: Option<&str>) -> laravel::Result<Vec<Contact>> {
    let ids: Vec<i64> = contact_ids(user).await?.into_iter().collect();
    let search = search.map(str::trim).filter(|search| !search.is_empty());
    let users = User::query()
        .filter(User::id.is_in(ids))
        .filter(search.map(|term| User::name.contains(term) | User::email.contains(term)))
        .order_by(User::name)
        .limit(50)
        .get()
        .await?;

    Ok(users.iter().map(contact).collect())
}

pub fn contact(user: &User) -> Contact {
    Contact {
        id: user.id,
        name: user.name.clone(),
        email: user.email.clone(),
        image_url: user.image_url.clone(),
    }
}

/// Finds the direct conversation between two users, or starts one.
pub async fn direct(user: &User, other_id: i64) -> laravel::Result<Conversation> {
    let (me, other) = (user.id, other_id);
    let existing = db::query!(
        "SELECT c.id FROM conversations c
           JOIN conversation_participants a ON a.conversation_id = c.id AND a.user_id = {me}
           JOIN conversation_participants b ON b.conversation_id = c.id AND b.user_id = {other}
          WHERE c.kind = 'direct'
          LIMIT 1"
    )
    .scalar::<i64>()
    .await?;

    if let Some(id) = existing {
        return Conversation::find_or_fail(id).await;
    }

    db::transaction(async |_| {
        let conversation = create!(Conversation {
            kind: "direct",
            created_by_id: user.id,
        })
        .await?;
        for user_id in [me, other] {
            create!(ConversationParticipant {
                conversation_id: conversation.id,
                user_id,
            })
            .await?;
        }
        Ok(conversation)
    })
    .await
}

pub async fn group(user: &User, title: &str, member_ids: &[i64]) -> laravel::Result<Conversation> {
    db::transaction(async |_| {
        let conversation = create!(Conversation {
            kind: "group",
            title: title.trim(),
            created_by_id: user.id,
        })
        .await?;

        let mut members: Vec<i64> = member_ids.to_vec();
        members.push(user.id);
        members.sort_unstable();
        members.dedup();
        for user_id in members {
            create!(ConversationParticipant {
                conversation_id: conversation.id,
                user_id,
            })
            .await?;
        }
        Ok(conversation)
    })
    .await
}

pub async fn participant(conversation_id: i64, user_id: i64) -> laravel::Result<Option<ConversationParticipant>> {
    ConversationParticipant::query()
        .filter(ConversationParticipant::conversation_id.eq(conversation_id))
        .filter(ConversationParticipant::user_id.eq(user_id))
        .filter(ConversationParticipant::left_at.is_null())
        .first()
        .await
}

pub async fn participant_ids(conversation_id: i64) -> laravel::Result<Vec<i64>> {
    ConversationParticipant::query()
        .filter(ConversationParticipant::conversation_id.eq(conversation_id))
        .filter(ConversationParticipant::left_at.is_null())
        .pluck(ConversationParticipant::user_id)
        .await
}

/// Whether the sender may post: in a direct conversation neither side may have blocked the other.
pub async fn can_post(conversation: &Conversation, sender: &User) -> laravel::Result<bool> {
    if participant(conversation.id, sender.id).await?.is_none() {
        return Ok(false);
    }
    if conversation.is_group() {
        return Ok(true);
    }

    let blocked = blocked_either_way(sender.id).await?;
    Ok(!participant_ids(conversation.id)
        .await?
        .iter()
        .any(|id| *id != sender.id && blocked.contains(id)))
}

/// Stores a message, marks it read for the sender, and pushes it to the other participants.
pub async fn send(conversation: &mut Conversation, sender: &User, body: &str) -> laravel::Result<Message> {
    let message = create!(Message {
        conversation_id: conversation.id,
        user_id: sender.id,
        body: body.trim(),
    })
    .await?;
    let now = laravel::now().timestamp();
    update!(conversation {
        last_message_at: Some(now)
    })
    .await?;
    mark_read(conversation.id, sender.id).await?;

    let recipients: Vec<i64> = participant_ids(conversation.id)
        .await?
        .into_iter()
        .filter(|id| *id != sender.id)
        .collect();
    for recipient in &recipients {
        broadcast::private(format!("users.{recipient}"))
            .send(
                "message.sent",
                json!({
                    "conversation_id": conversation.id,
                    "message_id": message.id,
                    "sender": sender.name,
                }),
            )
            .await?;
    }

    events::record(NewEvent {
        kind: "message.sent",
        organization_id: None,
        user_id: Some(sender.id),
        course_id: None,
        payload: json!({
            "conversation_id": conversation.id,
            "message_id": message.id,
            "recipient_ids": recipients,
        }),
        idempotency_key: Some(format!("message.sent:{}", message.id)),
    })
    .await?;

    Ok(message)
}

pub async fn mark_read(conversation_id: i64, user_id: i64) -> laravel::Result<()> {
    update!(ConversationParticipant::query().filter(
        ConversationParticipant::conversation_id.eq(conversation_id) & ConversationParticipant::user_id.eq(user_id)
    ) {
        last_read_at: Some(laravel::now().timestamp()),
    })
    .await?;
    Ok(())
}

/// Messages from others the user hasn't read, across all their conversations.
pub async fn unread_count(user_id: i64) -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT COUNT(*) FROM messages m
           JOIN conversation_participants p ON p.conversation_id = m.conversation_id
          WHERE p.user_id = {user_id} AND p.left_at IS NULL AND m.user_id <> {user_id}
            AND (p.last_read_at IS NULL OR m.created_at > p.last_read_at)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

pub async fn block(blocker_id: i64, blocked_id: i64) -> laravel::Result<()> {
    if blocker_id == blocked_id {
        return Ok(());
    }
    let exists = UserBlock::query()
        .filter(UserBlock::blocker_id.eq(blocker_id) & UserBlock::blocked_id.eq(blocked_id))
        .exists()
        .await?;
    if !exists {
        create!(UserBlock { blocker_id, blocked_id }).await?;
    }
    Ok(())
}

pub async fn unblock(blocker_id: i64, blocked_id: i64) -> laravel::Result<()> {
    UserBlock::query()
        .filter(UserBlock::blocker_id.eq(blocker_id) & UserBlock::blocked_id.eq(blocked_id))
        .delete()
        .await?;
    Ok(())
}

pub async fn blocked_by(user_id: i64) -> laravel::Result<Vec<i64>> {
    UserBlock::query()
        .filter(UserBlock::blocker_id.eq(user_id))
        .pluck(UserBlock::blocked_id)
        .await
}

async fn blocked_either_way(user_id: i64) -> laravel::Result<HashSet<i64>> {
    let blocks = UserBlock::query()
        .filter(UserBlock::blocker_id.eq(user_id) | UserBlock::blocked_id.eq(user_id))
        .get()
        .await?;

    Ok(blocks
        .iter()
        .map(|block| {
            if block.blocker_id == user_id {
                block.blocked_id
            } else {
                block.blocker_id
            }
        })
        .collect())
}

#[derive(Serialize)]
pub struct DigestLine {
    pub sender: String,
    pub excerpt: String,
    pub conversation_url: String,
}

/// Emails each participant a summary of messages still unread an hour after they arrived, at
/// most once per message: `digested_at` moves forward past everything included.
pub async fn send_digests() -> laravel::Result<usize> {
    let cutoff: Timestamp = (laravel::now() - 1.hours()).timestamp();
    let rows = db::query!(
        "SELECT DISTINCT p.id FROM conversation_participants p
           JOIN messages m ON m.conversation_id = p.conversation_id
          WHERE p.left_at IS NULL AND m.user_id <> p.user_id AND m.created_at <= {cutoff}
            AND (p.last_read_at IS NULL OR m.created_at > p.last_read_at)
            AND (p.digested_at IS NULL OR m.created_at > p.digested_at)"
    )
    .select()
    .await?;
    let participant_ids: Vec<i64> = rows.iter().filter_map(|row| row.try_get::<i64>("id").ok()).collect();

    let mut by_user: std::collections::BTreeMap<i64, Vec<DigestLine>> = Default::default();
    let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();
    for mut participant in ConversationParticipant::query()
        .filter(ConversationParticipant::id.is_in(participant_ids))
        .get()
        .await?
    {
        let since = participant.last_read_at.max(participant.digested_at);
        let mut messages = Message::query()
            .filter(Message::conversation_id.eq(participant.conversation_id))
            .filter(Message::user_id.ne(participant.user_id))
            .filter(Message::created_at.le(cutoff))
            .with(Message::user)
            .order_by(Message::id)
            .limit(20);
        if let Some(since) = since {
            messages = messages.filter(Message::created_at.gt(since));
        }
        for message in messages.get().await? {
            by_user.entry(participant.user_id).or_default().push(DigestLine {
                sender: message.user.name.clone(),
                excerpt: excerpt(&message.body),
                conversation_url: format!("{app_url}/dashboard/messages/{}", message.conversation_id),
            });
        }
        update!(participant {
            digested_at: Some(cutoff)
        })
        .await?;
    }

    let mut sent = 0;
    for (user_id, lines) in by_user {
        if lines.is_empty() || !preferences::allows(user_id, CATEGORY, Channel::Email).await? {
            continue;
        }
        let Some(user) = User::find(user_id).await? else {
            continue;
        };
        laravel::mail::to(&user)
            .queue(crate::mail::messaging::UnreadMessagesDigest::new(&user, lines))
            .await?;
        sent += 1;
    }

    Ok(sent)
}

fn excerpt(body: &str) -> String {
    let trimmed: String = body.chars().take(160).collect();
    if body.chars().count() > 160 {
        format!("{trimmed}…")
    } else {
        trimmed
    }
}
