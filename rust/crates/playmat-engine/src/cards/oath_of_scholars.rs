//! Oath of Scholars: "At the beginning of each player's upkeep, that player chooses target player who has more cards
//! in hand than they do and is their opponent. The first player may discard their hand and draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OathOfScholars.OathOfScholarsEffect", apply)];

/// The active player may discard their hand (at random order per XMage's `discard(size, true, false, ...)`) and draw
/// three cards.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    if !choose_use(game, d, active, "Discard your hand and draw 3 cards?")? {
        return Some(());
    }
    let size = game.player(active).hand.len() as i32;
    if size > 0 {
        discard_at_random(game, active, size);
    }
    draw(game, active, 3);
    Some(())
}
