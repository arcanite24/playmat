//! `OpponentHasNoCardsInHandCondition`: true if an opponent has no cards in hand.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("OpponentHasNoCardsInHandCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.opponents_of(you).into_iter().any(|opp| game.player(opp).hand.is_empty())
}
