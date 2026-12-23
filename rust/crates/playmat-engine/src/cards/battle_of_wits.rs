//! Battle of Wits: "At the beginning of your upkeep, if you have 200 or more cards in your library, you win the
//! game."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("BattleOfWits.BattleOfWitsCondition", two_hundred_cards)];

fn two_hundred_cards(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).library.len() >= 200
}
