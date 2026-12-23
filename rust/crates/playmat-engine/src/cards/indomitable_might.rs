//! Indomitable Might: "Enchanted creature gets +3/+3. Enchanted creature's controller may have it assign its combat
//! damage as though it weren't blocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "IndomitableMight.IndomitableMightEffect",
    AsThough::DamageNotBlocked(damage_not_blocked),
)];

fn damage_not_blocked(game: &Game, cx: &StaticCx, id: ObjId) -> Option<bool> {
    (game.attached(cx.source) == Some(id)).then_some(true)
}
