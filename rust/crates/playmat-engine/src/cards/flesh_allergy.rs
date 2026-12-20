//! Flesh Allergy: "As an additional cost to cast this spell, sacrifice a creature. Destroy target creature. Its
//! controller loses life equal to the number of creatures that died this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FleshAllergy.FleshAllergyEffect", apply)];

/// Makes the target creature's controller (using LKI if it was just destroyed) lose life equal to the number of
/// creatures that died this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(target)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let target_zcc = cx.item.target_zcc.first().and_then(|zs| zs.first()).copied();
    let controller = if game.obj(target).zone == Zone::Battlefield {
        game.obj(target).controller
    } else if let Some(seen) = game
        .watch
        .left_battlefield
        .iter()
        .rev()
        .find(|s| s.id == target && target_zcc.is_none_or(|z| s.zcc == z))
    {
        seen.controller
    } else {
        game.obj(target).controller
    };
    let amount = game.creatures_died as i32;
    if amount > 0 {
        lose_life_by(game, controller, amount, Some(cx.source_id()), false);
    }
    Some(())
}
