//! Time Spiral: "Exile Time Spiral. Each player shuffles their graveyard and hand into their library, then draws
//! seven cards. You untap up to six lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TimeSpiral.TimeSpiralEffect", apply)];

/// Each player in turn order shuffles all cards from their hand and graveyard into their library (skipping the
/// shuffle when both zones are empty).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&p| !game.player(p).lost).collect();
    for p in players {
        let mut to_lib = game.player(p).hand.clone();
        to_lib.extend(game.player(p).graveyard.iter().copied());
        if !to_lib.is_empty() {
            for card in to_lib {
                to_library(game, card, true);
            }
            let mut library = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    Some(())
}
