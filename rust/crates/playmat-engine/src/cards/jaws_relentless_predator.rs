//! Jaws, Relentless Predator: "Whenever a noncreature artifact is sacrificed or destroyed, Jaws deals 1 damage to
//! each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "JawsRelentlessPredator.JawsRelentlessPredatorTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new DamagePlayersEffect(1, TargetController.OPPONENT), StaticFilters.FILTER_PERMANENT_ARTIFACT, false)",
    noncreature_artifact_sacrificed_or_destroyed,
)];

fn noncreature_artifact_sacrificed_or_destroyed(game: &Game, item: &StackItem) -> bool {
    let Some(left_id) = item.left else {
        return false;
    };
    let Some(seen) = game.watch.left_battlefield.iter().rev().find(|l| l.id == left_id) else {
        return false;
    };
    if seen.creature {
        return false;
    }
    seen.died
        || game
            .watch
            .sacrificed_objs
            .iter()
            .any(|&(_, sid, sz)| sid == seen.id && sz == seen.zcc)
}
