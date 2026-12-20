//! Consecrated Sphinx: "Flying. Whenever an opponent draws a card, you may draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ConsecratedSphinx.ConsecratedSphinxTriggeredAbility",
    "new DrawCardOpponentTriggeredAbility(new DrawCardSourceControllerEffect(2), true, false)",
    on_battlefield,
)];

/// Matches Java's `checkTrigger`: the Sphinx must be on the battlefield when the draw event triggers,
/// with no intervening-if recheck on resolution.
fn on_battlefield(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.obj(item.card).zone == Zone::Battlefield
}
