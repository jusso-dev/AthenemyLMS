use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};
use serde::Serialize;

/// A discussion reply, @mention, or recording-published notice, mirroring an in-app notification.
#[derive(Clone, Serialize)]
pub struct CommunityNotice {
    pub subject: String,
    pub heading: String,
    pub recipient_name: String,
    pub course_title: String,
    pub body: String,
    pub excerpt: Option<String>,
    pub action_label: String,
    pub action_url: String,
}

impl Mailable for CommunityNotice {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(&self.subject)
            .view(view("mail.community.notice", data! { email => self }))
            .tag("template", "community"))
    }
}
