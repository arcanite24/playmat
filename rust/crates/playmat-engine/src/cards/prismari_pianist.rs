//! Prismari Pianist: "Whenever you cast an instant or sorcery spell, create a 1/1 blue and red
//! Elemental creature token. If that spell's mana value is 5 or greater, create three of those
//! tokens instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("PrismariPianist.PrismariPianistCondition", cond)];

fn cond(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return false;
    };
    game.watch
        .spells
        .iter()
        .rev()
        .find(|w| w.card == spell)
        .is_some_and(|w| w.mv >= 5)
}
