//! Incendiary Command: "each player discards all the cards in their hand, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IncendiaryCommand.IncendiaryCommandDrawEffect", apply)];

/// Players still in the game, from `you` in turn order (`getPlayersInRange`).
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|p| !game.player(*p).lost).collect()
}

/// Each player in turn order discards their entire hand, then draws as many cards as they discarded.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut to_draw: Vec<(Seat, usize)> = Vec::new();
    for p in in_range(game, cx.controller()) {
        let hand = game.player(p).hand.clone();
        if !hand.is_empty() {
            let n = hand.len();
            for c in hand {
                discard_card(game, p, c);
            }
            game.discarded_cards();
            to_draw.push((p, n));
        }
    }
    for (p, n) in to_draw {
        draw(game, p, n);
    }
    Some(())
}
