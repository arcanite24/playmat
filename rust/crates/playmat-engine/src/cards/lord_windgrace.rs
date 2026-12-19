//! Lord Windgrace: "+2: Discard a card, then draw a card. If a land card is discarded this way, draw an additional card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LordWindgrace.LordWindgraceEffect", apply)];

/// Discards a card; draws two cards if the discarded card is a land card, otherwise draws one card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discarded = discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let was_land = discarded.first().is_some_and(|&c| game.obj(c).def.is(CardType::Land));
    let n = if was_land { 2 } else { 1 };
    draw(game, you, n);
    Some(())
}
