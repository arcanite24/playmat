//! Coram, the Undertaker: "Coram, the Undertaker gets +X/+0, where X is the greatest power among creature cards in
//! all graveyards. Whenever Coram attacks, each player mills a card. During each of your turns, you may play a land
//! and cast a spell from among cards in graveyards that were put there from libraries this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("CoramTheUndertaker.CoramTheUndertakerValue", greatest_power_in_graveyards),
];

fn greatest_power_in_graveyards(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut best = 0i32;
    for seat in 0..game.seats() {
        for &card in &game.player(seat).graveyard {
            let def = &game.obj(card).def;
            if def.types.contains(&CardType::Creature) {
                best = best.max(def.power);
            }
        }
    }
    best
}
