//! Treasure Nabber: "Whenever an opponent taps an artifact for mana, gain control of that artifact until the end of
//! your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TreasureNabber.TreasureNabberAbility",
    "new TapForManaAllTriggeredAbility(new GainControlTargetEffect(Duration.UntilEndOfYourNextTurn), StaticFilters.FILTER_PERMANENT_ARTIFACT, SetTargetPointer.PERMANENT)",
    opponent_artifact,
)];

fn opponent_artifact(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    matches!(
        item.targets.first().and_then(|ts| ts.first()),
        Some(Target::Obj(id)) if game.obj(*id).controller != item.controller
    )
}
