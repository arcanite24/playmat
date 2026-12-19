//! Kiku, Night's Flower: "{2}{B}{B}, {T}: Target creature deals damage to itself equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KikuNightsFlower.KikuNightsFlowerEffect", apply)];

/// Has the target creature deal damage to itself equal to its power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield {
        let power = game.power_toughness(target).0;
        if power > 0 {
            deal_damage(game, target, Target::Obj(target), power, false);
        }
    }
    Some(())
}
