//! Diregraf Captain: "Deathtouch. Other Zombie creatures you control get +1/+1. Whenever another Zombie you control
//! dies, target opponent loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DiregrafCaptain.DiregrafCaptainTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new LoseLifeTargetEffect(1), false, StaticFilters.FILTER_ANOTHER_CREATURE_YOU_CONTROL)",
    died_zombie,
)];

/// Checks `checkTrigger` on the creature that died (last known information); returns true on resolution so there is
/// no intervening-if recheck.
fn died_zombie(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some((dead, controller)) = t.died else { return false };
    let o = game.obj(dead);
    let lki = o.lki_def.as_ref().unwrap_or(&o.def);
    dead != t.card && controller == t.controller && lki.subtypes.iter().any(|s| s == "Zombie")
}
