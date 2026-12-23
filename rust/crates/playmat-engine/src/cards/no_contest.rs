//! No Contest: "Target creature you control fights target creature with power less than its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "NoContest.TargetCreatureWithLessPowerPermanent",
    "new TargetPermanent(1, 1, new FilterCreaturePermanent(\"creature with power less than its power\"), false)",
    less_power,
)];

/// Only creatures with power strictly less than the first target's power (or any creature before the first target
/// is chosen, matching `TargetCreatureWithLessPowerPermanent.possibleTargets`).
fn less_power(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(first)) = game.chosen_before.first().copied() else {
        return true;
    };
    if id == first {
        return false;
    }
    game.power_toughness(id).0 < game.power_toughness(first).0
}
