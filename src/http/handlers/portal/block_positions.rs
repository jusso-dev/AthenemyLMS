use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::actions::{audit, portal};
use crate::http::handlers::portal::authorize_block;
use crate::models::{PortalBlock, User};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MoveBlock {
    direction: Direction,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    block: PortalBlock,
    Valid(form): Valid<MoveBlock>,
) -> laravel::Result<Redirect> {
    let (organization, _) = authorize_block(&user, &block).await?;

    let id = block.id;
    portal::move_block(block, matches!(form.direction, Direction::Up)).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.block_moved",
        "portal_block",
        id,
        json!({ "direction": form.direction }),
    )
    .await?;

    Ok(Redirect::back())
}
