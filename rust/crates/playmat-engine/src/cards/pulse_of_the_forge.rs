//! Pulse of the Forge: "Pulse of the Forge deals 4 damage to target player or planeswalker. Then if that player or
//! that planeswalker's controller has more life than you, return Pulse of the Forge to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulseOfTheForge.PulseOfTheForgeReturnToHandEffect", apply)];

/// Returns this spell to its owner's hand if the targeted player has more life than the controller.
/// Matches XMage's `game.getPlayer(source.getFirstTarget())`, which does not match a planeswalker target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if game.player(player).life > game.player(you).life {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
