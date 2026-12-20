//! Cut a Deal: "Each opponent draws a card, then you draw a card for each opponent who drew a card this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CutADeal.CutADealEffect", apply)];

/// Each living opponent draws one card, then the controller draws a card for each opponent who actually drew one.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut count = 0usize;
    for k in 1..seats {
        let p = (you + k) % seats;
        if game.player(p).lost || game.is_ally(you, p) {
            continue;
        }
        let before = game.player(p).drawn;
        draw(game, p, 1);
        if game.player(p).drawn > before {
            count += 1;
        }
    }
    if count > 0 {
        draw(game, you, count);
    }
    Some(())
}
