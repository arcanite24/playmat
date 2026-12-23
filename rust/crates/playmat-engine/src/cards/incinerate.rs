//! Incinerate: "Incinerate deals 3 damage to any target. A creature dealt damage this way can't be regenerated this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("Incinerate.IncinerateEffect", Rule::CantRegenerate(cant_regenerate))];

/// Uses `Game::damaged_by_source` (DamagedByWatcher) to prevent regeneration of creatures dealt damage by this
/// spell this turn.
fn cant_regenerate(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.damaged_by_source.iter().any(|&(s, o, z)| s == cx.source && o == id && z == zcc)
}
