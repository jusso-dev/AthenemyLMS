//! Open Badges 2.0 hosted verification documents, OB 3.0 credential shape, and image baking.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::{BadgeAward, BadgeClass, Organization};

pub const OB2_CONTEXT: &str = "https://w3id.org/openbadges/v2";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub fn app_url() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

pub fn assertion_url(award: &BadgeAward) -> String {
    format!("{}/badges/assertions/{}", app_url(), award.uuid)
}

pub fn class_url(badge: &BadgeClass) -> String {
    format!("{}/badges/{}", app_url(), badge.uuid)
}

pub fn class_image_url(badge: &BadgeClass) -> String {
    format!("{}/badges/{}/image", app_url(), badge.uuid)
}

pub fn issuer_url(organization: Option<&Organization>) -> String {
    match organization {
        Some(organization) => format!("{}/badges/issuers/{}", app_url(), organization.slug),
        None => format!("{}/badges/issuer", app_url()),
    }
}

/// `sha256$<hex>` of the lowercased email plus salt, as Open Badges hashed recipients expect.
pub fn recipient_hash(email: &str, salt: &str) -> String {
    let digest = Sha256::digest(format!("{}{salt}", email.trim().to_lowercase()).as_bytes());
    format!("sha256${}", hex::encode(digest))
}

pub fn assertion_json(award: &BadgeAward, badge: &BadgeClass) -> Value {
    let mut assertion = json!({
        "@context": OB2_CONTEXT,
        "type": "Assertion",
        "id": assertion_url(award),
        "recipient": {
            "type": "email",
            "hashed": true,
            "salt": award.recipient_salt,
            "identity": award.recipient_hash,
        },
        "badge": class_url(badge),
        "issuedOn": award.issued_at.to_string(),
        "verification": { "type": "hosted" },
        "image": format!("{}/image", assertion_url(award)),
    });
    if let Some(expires) = award.expires_at {
        assertion["expires"] = json!(expires.to_string());
    }
    if let Some(reason) = award.reason.as_deref().filter(|reason| !reason.is_empty()) {
        assertion["narrative"] = json!(reason);
    }
    assertion
}

/// The body a revoked hosted assertion answers with, alongside `410 Gone`.
pub fn revoked_json(award: &BadgeAward) -> Value {
    json!({
        "@context": OB2_CONTEXT,
        "type": "Assertion",
        "id": assertion_url(award),
        "revoked": true,
        "revocationReason": award.revocation_reason.clone().unwrap_or_else(|| "Revoked by the issuer.".into()),
    })
}

pub fn class_json(badge: &BadgeClass, organization: Option<&Organization>) -> Value {
    json!({
        "@context": OB2_CONTEXT,
        "type": "BadgeClass",
        "id": class_url(badge),
        "name": badge.name,
        "description": badge.description,
        "image": class_image_url(badge),
        "criteria": {
            "id": format!("{}#criteria", class_url(badge)),
            "narrative": criteria_narrative(badge),
        },
        "issuer": issuer_url(organization),
    })
}

pub fn issuer_json(organization: Option<&Organization>) -> Value {
    let config = laravel::config();
    match organization {
        Some(organization) => json!({
            "@context": OB2_CONTEXT,
            "type": "Issuer",
            "id": issuer_url(Some(organization)),
            "name": organization.name,
            "url": format!("{}/s/{}", app_url(), organization.slug),
            "email": organization.support_email.clone().unwrap_or_else(|| config.mail.from.email().to_owned()),
        }),
        None => json!({
            "@context": OB2_CONTEXT,
            "type": "Issuer",
            "id": issuer_url(None),
            "name": config.app.name,
            "url": app_url(),
            "email": config.mail.from.email().to_owned(),
        }),
    }
}

/// An unsigned Open Badges 3.0 `OpenBadgeCredential`, for wallets that import the VC shape.
pub fn credential_json(
    award: &BadgeAward,
    badge: &BadgeClass,
    organization: Option<&Organization>,
    issuer_name: &str,
) -> Value {
    let mut credential = json!({
        "@context": [
            "https://www.w3.org/ns/credentials/v2",
            "https://purl.imsglobal.org/spec/ob/v3p0/context-3.0.3.json",
        ],
        "id": format!("{}/credential", assertion_url(award)),
        "type": ["VerifiableCredential", "OpenBadgeCredential"],
        "name": badge.name,
        "issuer": { "id": issuer_url(organization), "type": ["Profile"], "name": issuer_name },
        "validFrom": award.issued_at.to_string(),
        "credentialSubject": {
            "type": ["AchievementSubject"],
            "identifier": [{
                "type": "IdentityObject",
                "identityHash": award.recipient_hash,
                "identityType": "emailAddress",
                "hashed": true,
                "salt": award.recipient_salt,
            }],
            "achievement": {
                "id": class_url(badge),
                "type": ["Achievement"],
                "name": badge.name,
                "description": badge.description,
                "criteria": { "narrative": criteria_narrative(badge) },
                "image": { "id": class_image_url(badge), "type": "Image" },
            },
        },
        "credentialStatus": { "id": assertion_url(award), "type": "1EdTechRevocationList" },
    });
    if let Some(expires) = award.expires_at {
        credential["validUntil"] = json!(expires.to_string());
    }
    credential
}

pub fn criteria_narrative(badge: &BadgeClass) -> String {
    badge
        .criteria_narrative
        .clone()
        .filter(|narrative| !narrative.trim().is_empty())
        .unwrap_or_else(|| format!("Awarded by the issuer for earning {}.", badge.name))
}

pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG_SIGNATURE)
}

/// Rejects SVGs that could run script when opened directly from our origin...
pub fn is_safe_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let lower = text.to_lowercase();
    lower.contains("<svg")
        && ![
            "<script",
            "javascript:",
            "<foreignobject",
            "<iframe",
            "<embed",
            "<object",
            "xlink:href=\"http",
            "href=\"http",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
        && !has_event_handler(&lower)
}

fn has_event_handler(lower: &str) -> bool {
    lower.match_indices(" on").any(|(index, _)| {
        lower[index + 3..]
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .count()
            > 0
            && lower[index + 3..]
                .trim_start_matches(|c: char| c.is_ascii_alphabetic())
                .trim_start()
                .starts_with('=')
    })
}

/// Bakes `assertion` into a PNG as an `iTXt` chunk keyed `openbadges`, replacing any earlier one.
pub fn bake_png(png: &[u8], assertion: &str) -> Option<Vec<u8>> {
    if !is_png(png) {
        return None;
    }

    let mut out = PNG_SIGNATURE.to_vec();
    let mut offset = PNG_SIGNATURE.len();
    while offset + 12 <= png.len() {
        let length = u32::from_be_bytes(png[offset..offset + 4].try_into().ok()?) as usize;
        let end = offset.checked_add(12 + length)?;
        if end > png.len() {
            return None;
        }
        let kind = &png[offset + 4..offset + 8];
        let data = &png[offset + 8..offset + 8 + length];

        if kind == b"IEND" {
            out.extend(chunk(b"iTXt", &itxt(assertion)));
        }
        if !(kind == b"iTXt" && data.starts_with(b"openbadges\0")) {
            out.extend_from_slice(&png[offset..end]);
        }
        if kind == b"IEND" {
            return Some(out);
        }
        offset = end;
    }

    None
}

/// Reads the `openbadges` iTXt text from a baked PNG.
pub fn unbake_png(png: &[u8]) -> Option<String> {
    let mut offset = PNG_SIGNATURE.len();
    while offset + 12 <= png.len() {
        let length = u32::from_be_bytes(png[offset..offset + 4].try_into().ok()?) as usize;
        let kind = &png[offset + 4..offset + 8];
        let data = png.get(offset + 8..offset + 8 + length)?;
        if kind == b"iTXt" && data.starts_with(b"openbadges\0") {
            let text = &data[b"openbadges\0".len() + 2..];
            let text = text.splitn(3, |byte| *byte == 0).nth(2)?;
            return String::from_utf8(text.to_vec()).ok();
        }
        offset += 12 + length;
    }

    None
}

fn itxt(text: &str) -> Vec<u8> {
    let mut data = b"openbadges\0".to_vec();
    data.extend_from_slice(&[0, 0]);
    data.push(0);
    data.push(0);
    data.extend_from_slice(text.as_bytes());
    data
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 12);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
    out
}

/// Bakes an SVG per OB 2.0: an `openbadges:assertion` element pointing at the hosted assertion.
pub fn bake_svg(svg: &str, assertion_id: &str, assertion: &str) -> Option<String> {
    let start = svg.find("<svg")?;
    let close = start + svg[start..].find('>')?;
    let (head, tail) = svg.split_at(close);
    let head = if head.contains("xmlns:openbadges") {
        head.to_owned()
    } else {
        format!("{head} xmlns:openbadges=\"https://openbadges.org\"")
    };
    let self_closing = head.ends_with('/');
    let head = head.trim_end_matches('/');
    let element = format!(
        "<openbadges:assertion verify=\"{}\"><![CDATA[{}]]></openbadges:assertion>",
        escape_xml(assertion_id),
        assertion.replace("]]>", "]]]]><![CDATA[>")
    );

    Some(if self_closing {
        format!("{head}>{element}</svg>")
    } else {
        format!("{head}>{element}{}", &tail[1..])
    })
}

/// A generated medallion for badges without an uploaded image.
pub fn default_svg(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.is_empty() {
        "★".to_owned()
    } else {
        initials
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256" role="img" aria-label="{label}"><circle cx="128" cy="128" r="120" fill="#071A3D"/><circle cx="128" cy="128" r="104" fill="none" stroke="#D4AF37" stroke-width="8"/><circle cx="128" cy="128" r="90" fill="none" stroke="#D4AF37" stroke-width="2" stroke-dasharray="4 6"/><text x="128" y="148" text-anchor="middle" font-family="Georgia, serif" font-size="64" font-weight="700" fill="#D4AF37">{initials}</text></svg>"##,
        label = escape_xml(name),
        initials = escape_xml(&initials),
    )
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_PIXEL_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00,
        0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff,
        0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn baking_a_png_round_trips_and_replaces_earlier_assertions() {
        let baked = bake_png(ONE_PIXEL_PNG, "https://example.test/a/1").unwrap();
        assert_eq!(unbake_png(&baked).as_deref(), Some("https://example.test/a/1"));
        assert!(baked.ends_with(&[0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82]));

        let rebaked = bake_png(&baked, "https://example.test/a/2").unwrap();
        assert_eq!(unbake_png(&rebaked).as_deref(), Some("https://example.test/a/2"));
        assert_eq!(rebaked.len(), baked.len());
    }

    #[test]
    fn svg_baking_adds_the_assertion_element() {
        let baked = bake_svg(&default_svg("Data Ace"), "https://x.test/a/1", "{\"id\":1}").unwrap();
        assert!(baked.contains("xmlns:openbadges=\"https://openbadges.org\""));
        assert!(baked.contains("<openbadges:assertion verify=\"https://x.test/a/1\"><![CDATA[{\"id\":1}]]>"));
        assert!(baked.ends_with("</svg>"));
    }

    #[test]
    fn unsafe_svgs_are_rejected() {
        assert!(is_safe_svg(default_svg("A").as_bytes()));
        assert!(!is_safe_svg(b"<svg><script>alert(1)</script></svg>"));
        assert!(!is_safe_svg(b"<svg onload =\"alert(1)\"></svg>"));
        assert!(!is_safe_svg(b"not an svg"));
    }

    #[test]
    fn recipient_hashes_match_the_open_badges_algorithm() {
        assert_eq!(
            recipient_hash("Learner@Example.test", "salt"),
            format!("sha256${}", hex::encode(Sha256::digest(b"learner@example.testsalt")))
        );
    }
}
