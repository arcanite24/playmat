//! Clamavus: "Proclamator Hailer: Each creature you control gets +1/+1 for each +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("Clamavus.ClamavusEffect", controlled_creature, Layer::ModifyPt(counter_boost))];

/// Matches each creature controlled by Clamavus's controller while Clamavus is on the battlefield.
fn controlled_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// Gives +1/+1 for each +1/+1 counter on the creature (Layer 7c).
fn counter_boost(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = game.obj(id).counter("+1/+1").max(0);
    (n, n)
}
