//! Repentance: "Target creature deals damage to itself equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Repentance.RepentanceEffect", apply)];

/// Makes the target creature deal damage to itself equal to its power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(perm).0;
    if power > 0 {
        deal_damage(game, perm, Target::Obj(perm), power, false);
    }
    Some(())
}
