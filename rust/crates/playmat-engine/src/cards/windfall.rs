//! Windfall: "Each player discards their hand, then draws cards equal to the greatest number of cards a player
//! discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Windfall.WindfallEffect", apply)];

/// Each player in turn order discards their hand, then each player in turn order draws cards equal to the greatest
/// number discarded this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut max_discarded = 0usize;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let mut count = 0usize;
        for c in hand {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                count += 1;
            }
        }
        if count > 0 {
            game.discarded_cards();
        }
        if count > max_discarded {
            max_discarded = count;
        }
    }
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if max_discarded > 0 {
            draw(game, p, max_discarded);
        }
    }
    Some(())
}
