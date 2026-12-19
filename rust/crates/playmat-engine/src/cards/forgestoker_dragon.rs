//! Forgestoker Dragon: "Flying. {1}{R}: Forgestoker Dragon deals 1 damage to target creature. That creature can't
//! block this combat. Activate only if Forgestoker Dragon is attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "ForgestokerDragon.CantBlockTargetEffect",
    is_target,
    &[Restrict::CantBlock(no_block)],
)
.args(&["one_of:Duration.EndOfCombat"])];

/// `CantBlockTargetEffect(Duration.EndOfCombat)`: the targeted creature can't block (resolved, it lasts until the
/// turn's cleanup, matching `flummoxed_cyclops.rs`: blocks only happen in combat, so only an additional combat phase
/// would differ).
fn is_target(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(permanent)
}

fn no_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
