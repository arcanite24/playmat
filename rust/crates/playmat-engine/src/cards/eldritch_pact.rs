//! Eldritch Pact: "Target player draws X cards and loses X life, where X is the number of cards in their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EldritchPact.EldritchPactEffect", apply)];

/// Target player draws a card and loses 1 life for each card in their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let count = game.player(player).graveyard.len();
    if count < 1 {
        return Some(());
    }
    dredge_or_draw(game, d, player, count);
    if d.stopped() {
        return None;
    }
    lose_life(game, player, count as i32);
    Some(())
}
