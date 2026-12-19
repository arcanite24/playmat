//! Alpha Brawl: "Target creature an opponent controls deals damage equal to its power to each other creature that
//! player controls, then each of those creatures deals damage equal to its power to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AlphaBrawl.AlphaBrawlEffect", apply)];

/// Deals damage from the target creature to each other active creature its controller controls, then each of those
/// creatures deals damage equal to its power back to the target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let obj = game.obj(target);
    if obj.zone != Zone::Battlefield || obj.phased_out {
        return Some(());
    }
    let owner = obj.controller;
    let power = game.power_toughness(target).0;
    let others = |g: &Game| -> Vec<ObjId> {
        g.battlefield
            .iter()
            .copied()
            .filter(|&id| {
                id != target && !g.obj(id).phased_out && g.obj(id).controller == owner && g.has_type(id, CardType::Creature)
            })
            .collect()
    };
    for perm in others(game) {
        deal_damage(game, target, Target::Obj(perm), power, false);
    }
    for perm in others(game) {
        let p_power = game.power_toughness(perm).0;
        deal_damage(game, perm, Target::Obj(target), p_power, false);
    }
    Some(())
}
