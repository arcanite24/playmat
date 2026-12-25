//! Primitive Etchings: "Reveal the first card you draw each turn. Whenever you reveal a creature card this way, draw
//! a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PrimitiveEtchings.PrimitiveEtchingsAbility",
    "new DrawNthCardTriggeredAbility(new DrawCardSourceControllerEffect(1), false, 1)",
    first_draw_is_creature,
)];

/// Checks that the card just drawn (last card in controller's hand) is a creature card.
fn first_draw_is_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(&card) = game.player(item.controller).hand.last() else {
        return false;
    };
    game.obj(card).def.types.contains(&CardType::Creature)
}
