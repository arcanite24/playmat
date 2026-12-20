//! Iridescent Drake: "Flying. When Iridescent Drake enters the battlefield, put target Aura card from a graveyard
//! onto the battlefield under your control attached to Iridescent Drake."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("IridescentDrake.IridescentDrakeEffect", apply)];

/// Returns the targeted Aura card from a graveyard onto the battlefield under the controller's control attached to
/// Iridescent Drake, if it can legally attach to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let Some(aura) = cx.obj(0) else { return Some(()) };
    if game.obj(aura).zone != Zone::Graveyard {
        return Some(());
    }
    let valid_target = match game.obj(aura).def.spell.targets.first() {
        Some(TargetDef::TargetPermanent { filter, .. }) => game.filter_matches(filter, you, Some(aura), src),
        _ => false,
    };
    if !valid_target || game.protected_from(src, aura) {
        return Some(());
    }
    let target_zcc = game.obj(src).zcc;
    game.attach_entering = Some((aura, src, target_zcc));
    enter_battlefield(game, d, aura, you, false);
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    Some(())
}
