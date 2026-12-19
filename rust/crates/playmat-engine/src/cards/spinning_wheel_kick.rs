//! Spinning Wheel Kick: "Target creature you control deals damage equal to its power to each of X target creatures
//! and/or planeswalkers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpinningWheelKick.SpinningWheelKickEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    for target in cx.objs(1) {
        if game.obj(target).zone == Zone::Battlefield {
            let power = game.power_toughness(creature).0;
            deal_damage(game, creature, Target::Obj(target), power, false);
        }
    }
    Some(())
}
