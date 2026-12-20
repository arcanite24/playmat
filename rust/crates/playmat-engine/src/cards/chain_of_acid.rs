//! Chain of Acid: "Destroy target noncreature permanent. Then that permanent's controller may copy this spell and may
//! choose a new target for that copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainOfAcid.ChainOfAcidEffect", apply)];

/// Destroys the targeted noncreature permanent, then lets its controller choose whether to copy this spell with
/// optional new targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let affected = game.obj(target).controller;
    destroy(game, target);
    if choose_use(game, d, affected, "Copy the spell?")? {
        copy_spell_with(game, d, cx.item, affected, true, false)?;
    }
    Some(())
}
