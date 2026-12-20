//! `CardsInTargetPlayerHandCount`: the number of cards in the first targeted player's hand
//! (Dreamborn Muse).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CardsInTargetPlayerHandCount", calc)];

fn calc(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let target = game
        .resolving_item
        .as_ref()
        .and_then(|i| match i.targets.first()?.first().copied() {
            Some(Target::Player(p)) => Some(p),
            _ => None,
        })
        .or_else(|| game.obj(source).chosen_player);
    match target {
        Some(p) => game.player(p).hand.len() as i32,
        None => 0,
    }
}
