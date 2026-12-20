//! Lothlorien Blade: "Whenever equipped creature attacks, it deals damage equal to its power to target creature
//! defending player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LothlorienBlade.LothlorienBladeEffect", apply)];

/// The equipped creature deals damage equal to its power to the targeted creature defending player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let Some((attacker, _)) = game.obj(cx.source_id()).attached_to else {
        return Some(());
    };
    let power = game.power_toughness(attacker).0;
    deal_damage(game, attacker, Target::Obj(target), power, false);
    Some(())
}
