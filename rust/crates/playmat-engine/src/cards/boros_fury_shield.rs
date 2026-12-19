//! Boros Fury-Shield: "Prevent all combat damage that would be dealt by target attacking or blocking creature this
//! turn. If {R} was spent to cast this spell, it deals damage to that creature's controller equal to the creature's
//! power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BorosFuryShield.BorosFuryShieldDamageEffect", apply)];

/// Deals damage equal to the target creature's power (or last known power) to that creature's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(o)) = cx.obj(0).map(Target::Obj).or_else(|| cx.item.targets.first()?.first().copied()) else {
        return Some(());
    };
    let zcc = cx.item.target_zcc.first().and_then(|zs| zs.first()).copied();
    let obj = game.obj(o);
    let controller = obj.controller;
    let power = if obj.zone == Zone::Battlefield && zcc.is_none_or(|z| z == obj.zcc) {
        game.power_toughness(o).0
    } else {
        obj.power_lki.unwrap_or(0)
    };
    if power > 0 {
        deal_damage(game, cx.source_id(), Target::Player(controller), power, false);
    }
    Some(())
}
