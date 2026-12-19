//! Molten Psyche: "Each player shuffles the cards from their hand into their library, then draws that many cards.
//! Metalcraft - If you control three or more artifacts, Molten Psyche deals damage to each opponent equal to the
//! number of cards that player has drawn this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoltenPsyche.MoltenPsycheEffect", apply)];

/// Each player shuffles their hand into their library, then draws that many cards. With metalcraft, deals damage to
/// each opponent equal to the number of cards they have drawn this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let in_range: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut to_draw: Vec<(Seat, usize)> = Vec::new();
    for &p in &in_range {
        let hand = game.player(p).hand.clone();
        if !hand.is_empty() {
            to_draw.push((p, hand.len()));
            for c in hand {
                to_library(game, c, true);
            }
        }
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    for (p, count) in to_draw {
        draw(game, p, count);
    }
    let artifacts = game
        .battlefield
        .iter()
        .filter(|&&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Artifact))
        .count();
    if artifacts >= 3 {
        let src = cx.source_id();
        for &p in &in_range {
            if p == you {
                continue;
            }
            let drawn = game.player(p).drawn as i32;
            if drawn > 0 {
                deal_damage(game, src, Target::Player(p), drawn, false);
            }
        }
    }
    Some(())
}
