//! `CardsInOpponentGraveyardCondition.TEN`: true when any living opponent has ten or more cards
//! in their graveyard.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("CardsInOpponentGraveyardCondition.TEN", opponent_has_ten_in_graveyard)];

fn opponent_has_ten_in_graveyard(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.opponents_of(you).into_iter().any(|opp| game.player(opp).graveyard.len() >= 10)
}
