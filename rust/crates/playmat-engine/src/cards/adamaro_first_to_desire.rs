//! Adamaro's power and toughness are the greatest opponent hand size.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("MostCardsInOpponentsHandCount", greatest_opponent_hand)];

fn greatest_opponent_hand(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    // Matches `AdamaroFirstToDesire.java`: `game.getOpponents(controllerId)` includes opponents even after they lose.
    (0..game.seats())
        .filter(|&s| s != you && !game.is_ally(you, s))
        .map(|opponent| game.player(opponent).hand.len() as i32)
        .max()
        .unwrap_or(0)
}
