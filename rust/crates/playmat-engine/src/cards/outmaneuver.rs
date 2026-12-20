//! Outmaneuver: "X target blocked creatures assign their combat damage this turn as though they weren't blocked."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("Outmaneuver.OutmaneuverEffect", AsThough::DamageNotBlocked(targeted))];

/// Targeted blocked creatures assign combat damage as though unblocked without prompting
fn targeted(game: &Game, cx: &StaticCx, attacker: ObjId) -> Option<bool> {
    cx.targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == attacker && game.obj(*o).zcc == *zcc))
        .then_some(false)
}
