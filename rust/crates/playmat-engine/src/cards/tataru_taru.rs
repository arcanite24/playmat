//! Tataru Taru: "When Tataru Taru enters, you draw a card and target opponent may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TataruTaru.TataruTaruEffect", apply)];

/// Asks the targeted opponent whether to draw a card, and draws one if they accept.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if choose_use(game, d, player, "Draw a card?")? {
        draw(game, player, 1);
    }
    Some(())
}
