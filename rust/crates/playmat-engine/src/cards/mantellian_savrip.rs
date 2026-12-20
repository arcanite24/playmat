//! Mantellian Savrip: "{5}{G}{G}: Monstrosity 2. Creatures with power less than Mantellian Savrip's power can't
//! block it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "MantellianSavrip.MantellianSavripRestrictionEffect",
    is_self,
    &[Restrict::CantBeBlocked(weaker_blocker)],
)];

/// Applies only to Mantellian Savrip itself.
fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && id == cx.source
}

/// Prevents creatures with power strictly less than the attacker's power from blocking it.
fn weaker_blocker(game: &Game, _cx: &StaticCx, attacker: ObjId, blocker: ObjId) -> bool {
    game.power_toughness(blocker).0 < game.power_toughness(attacker).0
}
