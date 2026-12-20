//! Borrowing 100,000 Arrows: "Draw a card for each tapped creature target opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Borrowing100000Arrows.Borrowing100000ArrowsEffect", apply)];

/// Counts the target opponent's tapped creatures and draws that many cards for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            o.controller == opponent && o.tapped && game.has_type(p, CardType::Creature)
        })
        .count();
    dredge_or_draw(game, d, cx.controller(), count);
    if d.stopped() {
        return None;
    }
    Some(())
}
