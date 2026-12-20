//! Winds of Change: "Each player shuffles the cards from their hand into their library, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WindsOfChange.WindsOfChangeEffect", apply)];

/// Each living player in turn order shuffles their hand into their library, then draws as many cards as were in their
/// hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut counts: Vec<(Seat, usize)> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        counts.push((p, hand.len()));
        for c in hand {
            to_library(game, c, true);
        }
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    for (p, n) in counts {
        if n > 0 {
            draw(game, p, n);
        }
    }
    Some(())
}
