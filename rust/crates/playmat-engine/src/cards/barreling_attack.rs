//! Barreling Attack: "Target creature gains trample until end of turn. When that creature becomes blocked this turn,
//! it gets +1/+1 until end of turn for each creature blocking it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BarrelingAttack.BarrelingAttackTriggeredAbility",
    "new BecomesBlockedAllTriggeredAbility(new BoostTargetEffect(BlockingCreatureCount.TARGET, BlockingCreatureCount.TARGET, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, true)",
    is_targeted_creature,
)];

/// `CREATURE_BLOCKED` for the creature targeted when Barreling Attack resolved (stored on `t.from_delayed` in
/// `game.delayed_triggers`). Once resolving, allows the trigger to proceed.
fn is_targeted_creature(game: &Game, t: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == t.from_delayed && r.card == t.card && r.ability == t.ability)
    {
        return true;
    }
    let Some(Target::Obj(blocked)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let Some(holder) = t.from_delayed else {
        return false;
    };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else {
        return false;
    };
    dt.targets.first().and_then(|g| g.first()).copied() == Some(Target::Obj(blocked))
        && dt.target_zcc.first().and_then(|g| g.first()).copied() == Some(game.obj(blocked).zcc)
}
