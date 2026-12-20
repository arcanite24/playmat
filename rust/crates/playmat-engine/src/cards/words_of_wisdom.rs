//! Words of Wisdom: "You draw two cards, then each other player draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WordsOfWisdom.WordsOfWisdomEffect", apply)];

/// Each player other than the controller draws a card in turn order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if p == you || game.player(p).lost {
            continue;
        }
        dredge_or_draw(game, d, p, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
