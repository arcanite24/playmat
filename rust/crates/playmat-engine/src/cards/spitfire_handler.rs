//! Spitfire Handler: "Spitfire Handler can't block creatures with power greater than Spitfire Handler's power.
//! {R}: Spitfire Handler gets +1/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "SpitfireHandler.SpitfireHandlerCantBlockEffect",
    is_source,
    &[Restrict::CantBlock(cant_block)],
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Can't block creatures with power greater than its own power
fn cant_block(game: &Game, _cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    game.power_toughness(attacker).0 > game.power_toughness(blocker).0
}
