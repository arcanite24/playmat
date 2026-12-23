//! Starlit Sanctum: "{W}, {T}, Sacrifice a Cleric creature: You gain life equal to the sacrificed creature's
//! toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StarlitSanctum.StarlitSanctumWhiteEffect", apply),
    Handler::effect("StarlitSanctum.StarlitSanctumBlackEffect", apply_black),
];

/// Grants life to the controller equal to the toughness of the Cleric creature sacrificed as the cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sac) = cx.item.sacrificed.first() else {
        return Some(());
    };
    let o = game.obj(sac);
    let toughness = o.lki_def.as_ref().map_or(o.def.toughness, |d| d.toughness);
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}

/// Causes target player to lose life equal to the power of the Cleric creature sacrificed as the cost.
fn apply_black(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sac) = cx.item.sacrificed.first() else {
        return Some(());
    };
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let o = game.obj(sac);
    let power = o.lki_def.as_ref().map_or(o.def.power, |d| d.power);
    if power > 0 {
        lose_life(game, target, power);
    }
    Some(())
}
