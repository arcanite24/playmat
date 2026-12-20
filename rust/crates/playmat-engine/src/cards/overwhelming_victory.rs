//! Overwhelming Victory: "Overwhelming Victory deals 5 damage to target creature. Each creature you control gains
//! trample and gets +X/+0 until end of turn, where X is the amount of excess damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OverwhelmingVictory.OverwhelmingVictoryEffect", apply)];

/// Deals 5 damage to the target creature tracking excess damage, then grants trample and +X/+0 until end of turn to
/// each creature you control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut excess = 0i32;
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            let zcc = game.obj(target).zcc;
            let before = game.watch.damage.len();
            deal_damage(game, cx.source_id(), Target::Obj(target), 5, false);
            excess = game.watch.damage[before..]
                .iter()
                .filter(|seen| seen.to == Target::Obj(target) && seen.to_zcc == zcc)
                .map(|seen| seen.excess.max(0))
                .sum();
        }
    }
    let own_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    for &c in &own_creatures {
        grant(game, c, &AbilityDef::TrampleAbility);
        if excess > 0 {
            boost(game, c, excess, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
