use laravel::config::Section;

/// Loopback CIDRs trusted when `TRUSTED_PROXIES` is unset, covering same-host TLS-terminating
/// reverse proxies without trusting arbitrary LAN or private-network peers by default.
pub const DEFAULT_TRUSTED_PROXIES: &[&str] = &["127.0.0.0/8", "::1"];

#[derive(Debug, Clone, Section)]
pub struct Proxies {
    /// Comma-separated proxy IPs or CIDRs, `*` to trust the calling proxy, or `none` to trust no
    /// proxies. When unset or blank, defaults to loopback addresses (or Laravel Cloud's built-in
    /// proxy trust when running on Cloud).
    #[env("TRUSTED_PROXIES")]
    pub trusted: Option<String>,
}

impl Proxies {
    pub fn entries(&self, laravel_cloud: bool) -> Option<Vec<String>> {
        match self.trusted.as_deref().map(str::trim) {
            Some(raw) if raw.eq_ignore_ascii_case("none") => Some(Vec::new()),
            Some(raw) if !raw.is_empty() => {
                let entries: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect();
                (!entries.is_empty()).then_some(entries)
            }
            _ if laravel_cloud => None,
            _ => Some(DEFAULT_TRUSTED_PROXIES.iter().map(|cidr| (*cidr).to_owned()).collect()),
        }
    }
}
