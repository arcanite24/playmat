//! Contest of Claws: "Target creature you control deals damage equal to its power to another target creature.
//! If excess damage was dealt this way, discover X, where X is that excess damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ContestOfClaws.ContestOfClawsDamageEffect", apply)];

/// First target creature deals damage equal to its power to the second target creature with excess tracked; if
/// excess damage is positive, the controller discovers that amount.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(own) = cx.obj(0) else {
        return Some(());
    };
    let Some(target) = cx.obj(1) else {
        return Some(());
    };
    if game.obj(own).zone != Zone::Battlefield || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(own).0.max(0);
    let zcc = game.obj(target).zcc;
    let before = game.watch.damage.len();
    deal_damage(game, own, Target::Obj(target), power, false);
    let excess: i32 = game.watch.damage[before..]
        .iter()
        .filter(|seen| seen.to == Target::Obj(target) && seen.to_zcc == zcc)
        .map(|seen| seen.excess.max(0))
        .sum();
    if excess > 0 && !discover(game, d, cx.controller(), excess) {
        return None;
    }
    Some(())
}
