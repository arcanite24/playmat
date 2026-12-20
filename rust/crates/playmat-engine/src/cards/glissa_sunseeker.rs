//! Glissa Sunseeker: "First strike. {T}: Destroy target artifact if its mana value is equal to the amount of unspent
//! mana you have."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlissaSunseeker.GlissaSunseekerEffect", apply)];

/// Destroys the targeted artifact if its mana value equals the controller's total unspent mana.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let total = game.player(cx.controller()).mana_pool.total();
    if game.obj(target).def.mana_value() == total {
        destroy(game, target);
    }
    Some(())
}
