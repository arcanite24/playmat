//! Forced March: destroy creatures with mana value X or less.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ForcedMarch.ForcedMarchPredicate", mv_at_most_x)];

fn mv_at_most_x(game: &Game, _: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(source) = source else { return false };
    let spell = game
        .resolving_item
        .as_ref()
        .filter(|item| item.card == source && item.ability.is_none())
        .or_else(|| game.stack.iter().rev().find(|item| item.card == source && item.ability.is_none()));
    let x = spell.map_or(0, |item| item.x);
    game.obj(id).def.mana_value() as i32 <= x
}
