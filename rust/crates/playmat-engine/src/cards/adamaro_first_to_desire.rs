//! Adamaro's power and toughness are the greatest opponent hand size.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("MostCardsInOpponentsHandCount", greatest_opponent_hand)];

fn greatest_opponent_hand(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .map(|opponent| game.player(opponent).hand.len() as i32)
        .max()
        .unwrap_or(0)
}
