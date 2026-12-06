use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use laravel::http::client::reqwest::Url;
use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// Rejects destinations that could reach internal services (SSRF): non-HTTPS, credentials,
/// non-443 ports, local hostnames, and literal private addresses. DNS is re-checked at send time.
pub fn validate(value: &str) -> Result<Url, &'static str> {
    if value.len() > 2048 {
        return Err("Webhook URLs must be at most 2048 characters.");
    }

    let url = Url::parse(value).map_err(|_| "Enter a valid HTTPS URL.")?;
    if url.scheme() != "https" {
        return Err("Webhook URLs must use HTTPS.");
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err("Webhook URLs cannot include credentials or fragments.");
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err("Webhook URLs must use the default HTTPS port.");
    }

    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty()
        || host == "localhost"
        || [".localhost", ".local", ".internal", ".lan", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
    {
        return Err("Webhook destinations must be public hosts.");
    }
    if let Ok(address) = host.parse::<IpAddr>()
        && !is_public(address)
    {
        return Err("Webhook destinations must be public hosts.");
    }

    Ok(url)
}

pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_public_v4(v4),
            None => is_public_v6(v6),
        },
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(address.is_unspecified()
        || address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_documentation()
        || address.is_multicast()
        || a == 0
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..=19).contains(&b))
        || a >= 240)
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let first = address.segments()[0];
    !(address.is_unspecified()
        || address.is_loopback()
        || address.is_multicast()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || first == 0x2001 && address.segments()[1] == 0x0db8)
}

/// DNS resolver for webhook delivery that refuses to connect when any answer is non-public,
/// pinning the connection to the vetted addresses so a rebinding answer cannot slip in.
pub struct PublicOnlyResolver;

impl Resolve for PublicOnlyResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 443)).await?.collect();
            if addresses.is_empty() || addresses.iter().any(|address| !is_public(address.ip())) {
                return Err("webhook destination resolves to a non-public address".into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}
