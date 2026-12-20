//! Visions of Beyond: "Draw a card. If a graveyard has twenty or more cards in it, draw three cards instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VisionsOfBeyond.VisionsOfBeyondEffect", apply)];

/// Draws three cards if any player in range has twenty or more cards in their graveyard, otherwise draws one card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let twenty_or_more = (0..n)
        .map(|k| (you + k) % n)
        .filter(|&p| !game.player(p).lost)
        .any(|p| game.player(p).graveyard.len() >= 20);
    let count = if twenty_or_more { 3 } else { 1 };
    draw(game, you, count);
    Some(())
}
