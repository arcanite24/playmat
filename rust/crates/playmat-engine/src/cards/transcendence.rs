//! Transcendence: "You don't lose the game for having 0 or less life. When you have 20 or more life, you lose the
//! game. Whenever you lose life, you gain 2 life for each 1 life you lost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Transcendence.TranscendenceStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT, ComparisonType.OR_GREATER, 0, new LoseGameSourceControllerEffect())",
    twenty_or_more_life,
)];

/// State trigger: fires when you have 20 or more life. Returns true on resolution (CR 603.8 state triggers have no
/// intervening "if" clause).
fn twenty_or_more_life(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.player(t.controller).life >= 20
}
