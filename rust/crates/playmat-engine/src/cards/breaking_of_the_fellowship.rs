//! Breaking of the Fellowship: "Target creature an opponent controls deals damage equal to its power to another
//! target creature that player controls. The Ring tempts you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreakingOfTheFellowship.BreakingOfTheFellowshipEffect", apply)];

/// First target creature deals damage equal to its power to the second target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(first) = cx.obj(0) else { return Some(()) };
    if game.obj(first).zone != Zone::Battlefield {
        return Some(());
    }
    let damage = game.power_toughness(first).0;
    if damage > 0 {
        if let Some(second) = cx.obj(1) {
            if game.obj(second).zone == Zone::Battlefield {
                deal_damage(game, first, Target::Obj(second), damage, false);
            }
        }
    }
    Some(())
}
