//! Pulse of the Dross: "Target player reveals three cards from their hand and you choose one of them. That player
//! discards that card. Then if that player has more cards in hand than you, return Pulse of the Dross to its owner's
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulseOfTheDross.PulseOfTheDrossReturnToHandEffect", apply)];

/// Returns this spell to its owner's hand if the target player has more cards in hand than the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if game.player(player).hand.len() > game.player(you).hand.len() {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
