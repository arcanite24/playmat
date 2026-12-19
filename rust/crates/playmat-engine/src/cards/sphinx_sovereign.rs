//! Sphinx Sovereign: "Flying. At the beginning of your end step, you gain 3 life if Sphinx Sovereign is untapped.
//! Otherwise, each opponent loses 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SphinxSovereign.SphinxSovereignEffect", apply)];

/// Gains 3 life if Sphinx Sovereign is on the battlefield and untapped; otherwise each opponent loses 3 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if !game.obj(src).tapped {
        gain_life(game, you, 3);
    } else {
        let seats = game.seats();
        for offset in 0..seats {
            let seat = (you + offset) % seats;
            if seat != you && !game.player(seat).lost {
                lose_life(game, seat, 3);
            }
        }
    }
    Some(())
}
