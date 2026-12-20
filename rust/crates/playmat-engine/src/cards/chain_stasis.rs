//! Chain Stasis: "You may tap or untap target creature. Then that creature's controller may pay {2}{U}. If the player
//! does, they may copy this spell and may choose a new target for that copy."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainStasis.ChainStasisEffect", apply)];

/// Optionally taps or untaps the target creature, then offers paying `{2}{U}` to let that creature's controller
/// copy the spell. Matches XMage Java line 81, which passes `controller.getId()` to `cost.pay` rather than
/// `permanent.getControllerId()`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return Some(());
    };
    cx.run_on(game, d, &[EffectDef::MayTapOrUntapTargetEffect], vec![Target::Obj(perm)]);
    if d.stopped() {
        return None;
    }
    let controller = cx.controller();
    let player = game.obj(perm).controller;
    let cost = ManaCost::parse("{2}{U}").ok()?;
    let paid = pay_mana(game, d, controller, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    if !choose_use(game, d, player, "Copy the spell?")? {
        return Some(());
    }
    if cx.item.ability.is_none() && cx.item.delayed.is_none() {
        copy_spell(game, d, cx.item, player);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
