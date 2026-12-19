//! Tales of the Ancestors: "Each player with fewer cards in hand than the player with the most cards in hand draws
//! cards equal to the difference. Foretell {1}{U}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TalesOfTheAncestors.TalesOfTheAncestorsEffect", apply)];

/// Finds the largest hand size among active players, then in turn order starting with the controller has each player
/// draw cards equal to the difference.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    let max_hand = order.iter().map(|&p| game.player(p).hand.len()).max().unwrap_or(0);
    for p in order {
        let diff = max_hand.saturating_sub(game.player(p).hand.len());
        if diff > 0 {
            draw(game, p, diff);
        }
    }
    Some(())
}
