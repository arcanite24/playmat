//! Veronica, Dissident Scribe: "Menace. Whenever Veronica, Dissident Scribe attacks, you may discard a card. If you
//! do, draw a card. Whenever you discard one or more nonland cards for the first time each turn, create a Junk token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VeronicaDissidentScribe.VeronicaDissidentScribeTriggeredAbility",
    "new DiscardOneOrMoreCardsTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenEffect(new JunkToken()), false, StaticFilters.FILTER_CARD_NON_LAND)",
    first_time_this_turn,
)];

/// Only triggers the first time each turn you discard one or more nonland cards.
fn first_time_this_turn(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let nonland_discards = game
        .discarded_this_turn
        .iter()
        .filter(|&&(id, _)| {
            let o = game.obj(id);
            o.owner == item.controller && !game.has_type(id, CardType::Land)
        })
        .count();
    let count_this_event = item.x.max(1) as usize;
    nonland_discards == count_this_event
}
