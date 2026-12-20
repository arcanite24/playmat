//! Viridian Revel: "Whenever an artifact is put into an opponent's graveyard from the battlefield, you may draw a
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ViridianRevel.ViridianRevelTriggeredAbility",
    "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new DrawCardSourceControllerEffect(1), true, StaticFilters.FILTER_PERMANENT_ARTIFACT, false, false)",
    opponents_graveyard,
)];

/// Matches when the artifact that died is owned by an opponent of this ability's controller.
fn opponents_graveyard(game: &Game, t: &StackItem) -> bool {
    let Some((died, _)) = t.died else { return false };
    game.obj(died).owner != t.controller
}
