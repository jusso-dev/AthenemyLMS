use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Stripe {
    #[env("STRIPE_SECRET_KEY")]
    pub secret_key: Option<String>,

    #[env("STRIPE_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,

    #[env("STRIPE_API_BASE", default = "https://api.stripe.com")]
    pub api_base: String,

    /// Dev-only simulated checkout; ignored outside `local` and `testing`.
    #[env("PAYMENTS_FAKE", default = false)]
    pub payments_fake: bool,
}

impl Stripe {
    pub fn secret_key(&self) -> Option<&str> {
        self.secret_key.as_deref().filter(|key| !key.is_empty())
    }

    pub fn webhook_secret(&self) -> Option<&str> {
        self.webhook_secret.as_deref().filter(|secret| !secret.is_empty())
    }
}
