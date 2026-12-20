//! Cramped Vents // Access Maze: "When you unlock this door, this Room deals 6 damage to target creature an opponent
//! controls. You gain life equal to the excess damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrampedVentsAccessMaze.CrampedVentsEffect", apply)];

/// Deals 6 damage to the targeted creature and gains life equal to the excess damage dealt.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let before = game.watch.damage.len();
    deal_damage(game, cx.source_id(), Target::Obj(target), 6, false);
    let excess: i32 = game.watch.damage[before..]
        .iter()
        .filter(|seen| seen.to == Target::Obj(target) && seen.to_zcc == zcc)
        .map(|seen| seen.excess.max(0))
        .sum();
    if excess > 0 {
        gain_life(game, cx.controller(), excess);
    }
    Some(())
}
