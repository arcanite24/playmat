//! Spirit Flare: "Tap target untapped creature you control. If you do, it deals damage equal to
//! its power to target attacking or blocking creature an opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpiritFlare.SpiritFlareEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(attacker).tapped {
        return Some(());
    }
    tap(game, attacker);
    let Some(target) = cx.obj(1) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(attacker).0;
    deal_damage(game, attacker, Target::Obj(target), power, false);
    Some(())
}
