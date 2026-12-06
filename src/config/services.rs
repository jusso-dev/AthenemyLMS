use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Local and test-only escape hatch for webhook SSRF checks. Hosts listed in
/// `WEBHOOK_ALLOWED_HOSTS` may be private or loopback and use HTTP or any port, but only when
/// `APP_ENV` is `local` or `testing`; production ignores the list entirely.
#[derive(Debug, Clone, Section)]
pub struct Webhooks {
    #[env("WEBHOOK_ALLOWED_HOSTS", separator = ",")]
    pub allowed_hosts: Vec<String>,
}
