//! Vigean Hydropon: "Graft 5. Vigean Hydropon can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "VigeanHydropon.VigeanHydroponEffect",
    is_self,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

fn is_self(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn always_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
