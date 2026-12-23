//! The Lady of Otaria: "At the beginning of each end step, if a land you controlled was put into a graveyard from
//! the battlefield this turn, reveal the top four cards of your library. You may put any number of Dwarf cards from
//! among them into your hand. Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("TheLadyOfOtaria.TheLadyOfOtariaCondition", check)];

/// True if a land permanent controlled by `you` died this turn.
fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch
        .left_battlefield
        .iter()
        .any(|l| l.died && l.controller == you && game.obj(l.id).def.types.contains(&CardType::Land))
}
