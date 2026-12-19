//! Chain of Smog: "Target player discards two cards. That player may copy this spell and may choose a new target for
//! that copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainOfSmog.ChainOfSmogEffect", apply)];

/// Target player discards two cards, then may copy this spell on the stack and choose a new target for the copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    discard(game, d, target, 2);
    if d.stopped() {
        return None;
    }
    if choose_use(game, d, target, "Copy the spell?")?
        && (game.obj(cx.source_id()).zone == Zone::Stack
            || game.resolving_item.as_ref().is_some_and(|i| i.card == cx.source_id()))
        && copy_spell_with(game, d, cx.item, target, true, false).is_none()
    {
        return None;
    }
    Some(())
}
