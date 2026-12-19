//! Endless Whispers: "Each creature has 'When this creature dies, choose target opponent. That player puts this card
//! from its owner's graveyard onto the battlefield under their control at the beginning of the next end step.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EndlessWhispers.ReturnSourceToBattlefieldEffect", apply)];

/// Returns the source card from its owner's graveyard onto the battlefield under the target player's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let Some(player) = cx.player(0) else { return Some(()) };
    enter_battlefield(game, d, src, player, false);
    if d.stopped() {
        return None;
    }
    Some(())
}
