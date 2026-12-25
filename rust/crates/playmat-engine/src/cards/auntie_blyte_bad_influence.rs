//! Auntie Blyte, Bad Influence: "Whenever a source you control deals damage to you, put that many +1/+1 counters on
//! Auntie Blyte, Bad Influence."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AuntieBlyteBadInfluence.AuntieBlyteBadInfluenceTriggeredAbility",
    "new DamagedPlayerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(0), SavedDamageValue.MANY))",
    your_source_damaged_you,
)];

/// Matches `DAMAGED_PLAYER` where a source controlled by this ability's controller dealt damage to them.
fn your_source_damaged_you(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(src) = item.entering else { return false };
    let you = item.controller;
    if item.x <= 0 || game.obj(src).controller != you {
        return false;
    }
    game.watch
        .damage
        .last()
        .is_some_and(|d| d.source == src && d.source_controller == you && d.to == Target::Player(you))
}
