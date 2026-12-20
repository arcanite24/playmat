//! Jackdaw Savior: "Flying. Whenever Jackdaw Savior or another creature you control with flying dies, return another
//! target creature card with lesser mana value from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("JackdawSavior.JackdawSaviorPredicate", another_lesser_than_died)];

/// Matches a card that is not the dying creature itself and has a strictly lesser mana value than it
/// (`getValue("creatureDied")`).
fn another_lesser_than_died(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let item = game
        .resolving_item
        .as_ref()
        .filter(|i| i.card == src && i.ability.is_some())
        .or_else(|| game.stack.last().filter(|i| i.card == src && i.ability.is_some()));
    let Some((died, _)) = item.and_then(|i| i.died) else { return false };
    id != died && game.obj(id).def.mana_value() < game.obj(died).def.mana_value()
}
