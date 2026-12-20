//! Wirecat: "Wirecat can't attack or block if an enchantment is on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "Wirecat.WirecatEffect",
    applies,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.battlefield.iter().any(|&o| game.has_type(o, CardType::Enchantment))
}

fn always_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
