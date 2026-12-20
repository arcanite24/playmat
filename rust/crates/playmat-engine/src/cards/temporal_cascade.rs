//! Temporal Cascade: "Choose one - Each player shuffles their hand and graveyard into their library; or each player
//! draws seven cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemporalCascade.TemporalCascadeDrawEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if !game.player(p).lost {
            dredge_or_draw(game, d, p, 7);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
