//! Mindlock Orb: "Players can't search libraries."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("MindlockOrb.MindlockRuleModifyingEffect", Rule::CantSearchLibrary(always))];

fn always(_: &Game, _: &StaticCx, _: Seat, _: Seat, _: ObjId) -> bool {
    true
}
