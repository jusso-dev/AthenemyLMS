use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, SinglePart, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// SMTP delivery for self-hosted installs (e.g. Mailpit or a relay on the homelab).
#[derive(Clone, Debug)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub tls: bool,
}

impl SmtpConfig {
    pub fn from_env(env: &laravel::config::Env) -> Self {
        Self {
            host: env.get("SMTP_HOST").unwrap_or_else(|| "127.0.0.1".into()),
            port: env
                .get("SMTP_PORT")
                .and_then(|port: String| port.parse().ok())
                .unwrap_or(1025),
            username: env.get("SMTP_USERNAME").filter(|value: &String| !value.is_empty()),
            password: env.get("SMTP_PASSWORD").filter(|value: &String| !value.is_empty()),
            tls: env.get("SMTP_TLS").is_some_and(|value: String| value == "true"),
        }
    }
}

pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let mut builder = if config.tls {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
        }
        .port(config.port);

        if let (Some(user), Some(pass)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }

        Ok(Self {
            mailer: builder.build(),
        })
    }
}

fn mailbox(address: &Address) -> laravel::Result<Mailbox> {
    let email = address.email().parse()?;
    Ok(Mailbox::new(address.name().map(str::to_owned), email))
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut builder = Message::builder().from(mailbox(email.from())?).subject(email.subject());

        for to in email.to() {
            builder = builder.to(mailbox(to)?);
        }
        for cc in email.cc() {
            builder = builder.cc(mailbox(cc)?);
        }
        for bcc in email.bcc() {
            builder = builder.bcc(mailbox(bcc)?);
        }
        for reply_to in email.reply_to() {
            builder = builder.reply_to(mailbox(reply_to)?);
        }

        let text = email.text().unwrap_or_default().to_owned();
        let message = match email.html() {
            Some(html) => builder.multipart(MultiPart::alternative_plain_html(text, html.to_owned())),
            None => builder.singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(text)),
        }?;

        let response = self.mailer.send(message).await?;

        Ok(SentMessage::new(response.message().collect::<Vec<_>>().join(" ")))
    }
}
