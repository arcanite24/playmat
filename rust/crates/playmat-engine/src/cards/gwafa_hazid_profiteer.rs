//! Gwafa Hazid, Profiteer: "{W}{U}, {T}: Put a bribery counter on target creature you don't control. Its controller
//! draws a card. Creatures with bribery counters on them can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "GwafaHazidProfiteer.GwafaHazidProfiteerEffect",
    has_bribery_counter,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

fn has_bribery_counter(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).counter("bribery") > 0
}

fn always_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
