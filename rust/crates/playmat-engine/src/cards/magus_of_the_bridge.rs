//! Magus of the Bridge: "Whenever a nontoken creature is put into your graveyard from the battlefield, create a 2/2
//! black Zombie creature token. When a creature is put into an opponent's graveyard from the battlefield, exile Magus
//! of the Bridge."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MagusOfTheBridge.MagusOfTheBridgeTriggeredAbility",
    "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new ExileSourceEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, false, false)",
    opponents_graveyard,
)];

/// Matches when the dying creature's owner is an opponent of the trigger's controller.
fn opponents_graveyard(game: &Game, t: &StackItem) -> bool {
    let Some((died, _)) = t.died else { return false };
    game.obj(died).owner != t.controller
}
