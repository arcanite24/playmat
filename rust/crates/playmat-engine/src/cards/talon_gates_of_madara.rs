//! Talon Gates of Madara: "{4}: Put Talon Gates of Madara from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TalonGatesOfMadara.TalonGatesOfMadaraEffect", apply)];

/// Puts Talon Gates of Madara from its controller's hand onto the battlefield if it is still there.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.player(you).hand.contains(&src) {
        enter_battlefield(game, d, src, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
