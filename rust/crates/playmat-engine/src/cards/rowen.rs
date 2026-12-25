//! Rowen: "Reveal the first card you draw each turn. Whenever you reveal a basic land card this way, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Rowen.RowenAbility",
    "new DrawNthCardTriggeredAbility(new DrawCardSourceControllerEffect(1), false, 1)",
    first_draw_is_basic_land,
)];

/// Checks that the card just drawn (last card in controller's hand) is a basic land card.
fn first_draw_is_basic_land(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(&card) = game.player(item.controller).hand.last() else {
        return false;
    };
    let def = &game.obj(card).def;
    def.types.contains(&CardType::Land) && def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("BASIC"))
}
