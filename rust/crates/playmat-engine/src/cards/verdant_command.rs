//! Verdant Command: "Choose two -- Target player creates two tapped 1/1 green Squirrel creature tokens. Counter target
//! loyalty ability of a planeswalker. Exile target card from a graveyard. Target player gains 3 life."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("VerdantCommand.VerdantCommandPredicate", is_planeswalker_loyalty_ability)];

/// Matches stack objects that are loyalty abilities of a planeswalker.
fn is_planeswalker_loyalty_ability(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack.iter().any(|item| {
        item.card == id
            && item.ability.is_some_and(|(k, _)| {
                matches!(game.item_def(item).abilities.get(k), Some(AbilityDef::LoyaltyAbility { .. }))
            })
            && game.has_type(id, CardType::Planeswalker)
    })
}
