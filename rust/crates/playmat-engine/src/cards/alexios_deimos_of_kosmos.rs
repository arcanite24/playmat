//! Alexios, Deimos of Kosmos: "Trample. Alexios, Deimos of Kosmos attacks each combat if able, can't be sacrificed,
//! and can't attack its owner. At the beginning of each player's upkeep, that player gains control of Alexios, untaps
//! it, and puts a +1/+1 counter on it. It gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "AlexiosDeimosOfKosmos.AlexiosDeimosOfKosmosRestrictionEffect",
    cant_attack_owner_applies,
    &[Restrict::CantAttack(always_true)],
)];

/// Restricts the creature from attacking while controlled by someone other than its owner (2-player approximation, as
/// `Restrict::CantAttack` has no defender parameter).
fn cant_attack_owner_applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    game.seats() == 2 && permanent == cx.source && game.obj(permanent).controller != game.obj(permanent).owner
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
