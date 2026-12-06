use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::{Map, Value, json};

use crate::actions::{audit, portal};
use crate::http::handlers::portal::{authorize_block, authorize_page};
use crate::models::{PortalBlock, PortalBlockType, PortalPage, User};

const TEXT_KEYS: &[&str] = &["eyebrow", "heading", "body", "cta_label", "image_alt", "caption"];
const MAX_TEXT: usize = 4000;

#[laravel::input]
#[validate(authenticated)]
pub struct NewBlock {
    kind: PortalBlockType,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BlockForm {
    #[validate(required, json, max_length(20000))]
    config: String,
    #[validate(image, max_kilobytes(4096))]
    image: Option<UploadedFile>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    page: PortalPage,
    Valid(form): Valid<NewBlock>,
) -> laravel::Result<Redirect> {
    let (organization, _) = authorize_page(&user, &page).await?;

    let position = portal::next_position(page.id).await?;
    let block = portal::add_block(&page, form.kind, position).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.block_added",
        "portal_block",
        block.id,
        json!({ "page_id": page.id, "type": block.kind }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Block added."))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut block: PortalBlock,
    Valid(form): Valid<BlockForm>,
) -> laravel::Result<Redirect> {
    let (organization, _) = authorize_block(&user, &block).await?;
    let submitted: Value = serde_json::from_str(&form.config)?;
    let mut config = match sanitize(block.kind, &submitted) {
        Ok(config) => config,
        Err(message) => invalid!(config => message),
    };

    if let Some(image) = &form.image {
        let path = image
            .store(format!("portals/{}/blocks", organization.id))
            .disk("public")
            .await?;
        config.insert(
            "image_url".into(),
            Value::String(storage::disk("public")?.url(&path).await?),
        );
    }

    update!(block {
        config: Value::Object(config)
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.block_updated",
        "portal_block",
        block.id,
        json!({ "type": block.kind }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Block saved as a draft."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, block: PortalBlock) -> laravel::Result<Redirect> {
    let (organization, page) = authorize_block(&user, &block).await?;

    let (id, kind) = (block.id, block.kind);
    block.delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.block_removed",
        "portal_block",
        id,
        json!({ "page_id": page.id, "type": kind }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Block removed."))
}

/// Keeps only the keys a block type renders, capping text and rejecting unsafe links.
pub fn sanitize(kind: PortalBlockType, value: &Value) -> Result<Map<String, Value>, String> {
    let Some(input) = value.as_object() else {
        return Err("Block settings must be a JSON object.".into());
    };
    let mut config = Map::new();

    for key in TEXT_KEYS {
        if let Some(text) = input.get(*key).and_then(Value::as_str) {
            config.insert((*key).into(), Value::String(truncate(text)));
        }
    }
    for key in ["cta_href", "image_url"] {
        match input.get(key).and_then(Value::as_str).map(str::trim) {
            Some("") => {
                config.insert(key.into(), Value::String(String::new()));
            }
            Some(href) if portal::is_portal_href(href) => {
                config.insert(key.into(), Value::String(href.into()));
            }
            Some(_) => return Err(format!("{key} must be a relative path or an http(s) URL.")),
            None => {}
        }
    }
    if let Some(limit) = input.get("course_limit").and_then(Value::as_i64) {
        config.insert("course_limit".into(), json!(limit.clamp(1, 24)));
    }
    if let Some(side) = input.get("image_side").and_then(Value::as_str) {
        config.insert(
            "image_side".into(),
            json!(if side == "left" { "left" } else { "right" }),
        );
    }

    match kind {
        PortalBlockType::Faq => {
            config.insert("items".into(), items(input, &["question", "answer"]));
        }
        PortalBlockType::Testimonials => {
            config.insert("items".into(), items(input, &["quote", "author"]));
        }
        _ => {}
    }

    Ok(config)
}

fn items(input: &Map<String, Value>, keys: &[&str]) -> Value {
    let items = input
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_object)
                .take(30)
                .map(|item| {
                    keys.iter()
                        .map(|key| {
                            let text = item.get(*key).and_then(Value::as_str).unwrap_or_default();
                            ((*key).to_owned(), Value::String(truncate(text)))
                        })
                        .collect::<Map<_, _>>()
                })
                .filter(|item| {
                    item.values()
                        .any(|value| value.as_str().is_some_and(|text| !text.trim().is_empty()))
                })
                .map(Value::Object)
                .collect()
        })
        .unwrap_or_default();

    Value::Array(items)
}

fn truncate(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}
