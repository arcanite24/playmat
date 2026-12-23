//! Abaddon the Despoiler: "During your turn, spells you cast from your hand with mana value X or less have cascade,
//! where X is the total amount of life your opponents have lost this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("AbaddonTheDespoiler.AbaddonTheDespoilerPredicate", mv_le_opp_life_lost)];

fn mv_le_opp_life_lost(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let owner = game.obj(id).owner;
    let total_lost: i32 = (0..game.seats())
        .filter(|&p| p != owner)
        .map(|p| game.player(p).life_lost)
        .sum();
    game.obj(id).def.mana_value() as i32 <= total_lost
}
