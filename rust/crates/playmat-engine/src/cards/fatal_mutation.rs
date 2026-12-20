//! Fatal Mutation: "Enchant creature. When enchanted creature is turned face up, destroy it. It can't be
//! regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FatalMutation.FatalMutationAbility",
    "new TurnedFaceUpAllTriggeredAbility($0, StaticFilters.FILTER_PERMANENT, true)",
    is_enchanted,
)];

/// Matches when the permanent turned face up is the permanent this Aura is (or was) attached to.
fn is_enchanted(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(&Target::Obj(turned)) = t.targets.first().and_then(|ts| ts.first()) else {
        return false;
    };
    let aura = game.obj(t.card);
    let on = if aura.zone == Zone::Battlefield { aura.attached_to } else { aura.lki_attached_to };
    on.is_some_and(|(o, _)| o == turned)
}
