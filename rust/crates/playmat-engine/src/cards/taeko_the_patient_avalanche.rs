//! Taeko, the Patient Avalanche: "Taeko, the Patient Avalanche enters tapped. Whenever another creature you control
//! leaves the battlefield, if it didn't die, scry 1 and put a +1/+1 counter on Taeko. Whenever Taeko attacks, you may
//! pay {U/B}. When you do, target attacking creature can't be blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TaekoThePatientAvalanche.TaekoThePatientAvalancheTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new ScryEffect(1, false), StaticFilters.FILTER_ANOTHER_CREATURE_YOU_CONTROL)",
    left_without_dying,
)];

/// `ZONE_CHANGE` from the battlefield to any zone other than a graveyard (the outer constructor's `addEffect` appends
/// the +1/+1 counter effect). Returns true on resolution because this is checked when the creature leaves.
fn left_without_dying(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.left.is_some_and(|id| game.obj(id).zone != Zone::Graveyard)
}
