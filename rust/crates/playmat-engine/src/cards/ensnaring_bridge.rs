//! Ensnaring Bridge: "Creatures with power greater than the number of cards in your hand can't attack."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "EnsnaringBridge.EnsnaringBridgeRestrictionEffect",
    applies,
    &[Restrict::CantAttack(always)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && game.power_toughness(id).0 > game.player(cx.controller).hand.len() as i32
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
