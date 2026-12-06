use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::authorize_participant;
use crate::actions::audit;
use crate::models::{AdminPolicy, Conversation, Message, MessageReport, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ReportConversation {
    #[validate(required, min_length(3), max_length(2000))]
    reason: String,
    reported_user_id: Option<i64>,
}

/// Any participant can flag a conversation for site moderators.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    conversation: Conversation,
    Valid(form): Valid<ReportConversation>,
) -> laravel::Result<Redirect> {
    authorize_participant(&user, &conversation).await?;

    let report = create!(MessageReport {
        conversation_id: conversation.id,
        reporter_id: user.id,
        reported_user_id: form.reported_user_id.filter(|id| *id != user.id),
        reason: form.reason.trim(),
    })
    .await?;
    audit::log(
        None,
        Some(user.id),
        "messaging.reported",
        "conversation",
        conversation.id,
        json!({ "report_id": report.id }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Thanks — a moderator will review this conversation."))
}

/// Site admins review reported conversations, including the full message history.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let reports = MessageReport::query()
        .with((MessageReport::reporter, MessageReport::reported_user))
        .order_by(MessageReport::status.desc())
        .order_by(MessageReport::id.desc())
        .limit(100)
        .get()
        .await?;

    Ok(inertia::render("messaging/Reports", props! { reports }))
}

pub async fn show(Authenticated(user): Authenticated<User>, message_report: MessageReport) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let messages = Message::query()
        .filter(Message::conversation_id.eq(message_report.conversation_id))
        .with(Message::user)
        .order_by(Message::id)
        .limit(500)
        .get()
        .await?;
    audit::log(
        None,
        Some(user.id),
        "messaging.report_viewed",
        "message_report",
        message_report.id,
        json!({ "conversation_id": message_report.conversation_id }),
    )
    .await?;

    Ok(inertia::render(
        "messaging/Report",
        props! { report => message_report, messages },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut message_report: MessageReport,
) -> laravel::Result<Redirect> {
    user.authorize(AdminPolicy::administer, ()).await?;

    update!(message_report {
        status: "resolved",
        resolved_by_id: Some(user.id),
        resolved_at: Some(laravel::now().timestamp()),
    })
    .await?;
    audit::log(
        None,
        Some(user.id),
        "messaging.report_resolved",
        "message_report",
        message_report.id,
        json!({}),
    )
    .await?;

    Ok(Redirect::to("/dashboard/admin/message-reports").with("status", "Report resolved."))
}
