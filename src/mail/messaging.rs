use laravel::mail::Mailable;
use serde::Serialize;

use crate::actions::messaging::DigestLine;
use crate::models::User;
use crate::support::i18n;

#[derive(Serialize)]
pub struct DigestText {
    pub heading: String,
    pub greeting: String,
    pub intro: String,
    pub action: String,
    pub footer: String,
}

/// A summary of messages a learner hasn't read yet, in their language.
#[derive(Mailable)]
#[mail(subject = "{subject}", view = "mail.messaging.digest")]
pub struct UnreadMessagesDigest {
    pub subject: String,
    pub locale: String,
    pub text: DigestText,
    pub lines: Vec<DigestLine>,
    pub inbox_url: String,
}

impl UnreadMessagesDigest {
    pub fn new(user: &User, lines: Vec<DigestLine>) -> Self {
        let locale = i18n::locale_of(user);
        let count = lines.len().to_string();
        let t = |key: &str| i18n::t(&locale, key, &[("count", &count), ("name", &user.name)]);

        Self {
            subject: t("mail.digest.subject"),
            text: DigestText {
                heading: t("mail.digest.heading"),
                greeting: t("mail.greeting"),
                intro: t("mail.digest.intro"),
                action: t("mail.digest.action"),
                footer: t("mail.digest.footer"),
            },
            locale,
            lines,
            inbox_url: format!("{}/dashboard/messages", laravel::config().app.url.trim_end_matches('/')),
        }
    }
}
