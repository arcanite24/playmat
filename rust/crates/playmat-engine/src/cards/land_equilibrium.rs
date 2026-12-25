//! Land Equilibrium: "If an opponent who controls at least as many lands as you do would put a land onto the
//! battlefield, that player instead puts that land onto the battlefield then sacrifices a land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LandEquilibrium.LandEquilibriumAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new SacrificeEffect(StaticFilters.FILTER_LAND, 1, \"\"), StaticFilters.FILTER_LAND, false, SetTargetPointer.PLAYER)",
    check,
)];

/// Triggers when an opponent puts a land onto the battlefield while controlling at least as many lands as you do
/// before it entered (strictly more after it enters, matching Java's `numMyLands < theirLands`).
/// No intervening-if recheck on resolution.
fn check(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Player(opp)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if opp == item.controller {
        return false;
    }
    let my_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == item.controller && game.has_type(id, CardType::Land))
        .count();
    let their_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == opp && game.has_type(id, CardType::Land))
        .count();
    my_lands < their_lands
}
