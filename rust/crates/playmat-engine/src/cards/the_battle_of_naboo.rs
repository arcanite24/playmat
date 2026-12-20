//! The Battle of Naboo: "Return X target creatures to their owner's hands. Draw twice that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBattleOfNaboo.TheBattleOfNabooEffect", apply)];

/// Draws twice X cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x > 0 {
        draw(game, cx.controller(), (2 * x) as usize);
    }
    Some(())
}
