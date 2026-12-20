//! Arcbond: "Choose target creature. Whenever that creature is dealt damage this turn, it deals that much damage to
//! each other creature and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Arcbond.ArcbondDelayedTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new ArcbondEffect(), StaticFilters.FILTER_PERMANENT, SetTargetPointer.PERMANENT, false)",
        same_creature,
    ),
    Handler::effect("Arcbond.ArcbondEffect", deal_arcbond_damage),
];

/// Matches only when the damaged permanent is the exact object targeted by Arcbond (matching zone-change count).
fn same_creature(game: &Game, item: &StackItem) -> bool {
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else { return false };
    let Some(&Target::Obj(chosen)) = dt.targets.first().and_then(|ts| ts.first()) else { return false };
    let Some(&chosen_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()) else { return false };
    let Some(&Target::Obj(damaged)) = item.targets.first().and_then(|ts| ts.first()) else { return false };
    let Some(&damaged_zcc) = item.target_zcc.first().and_then(|zs| zs.first()) else { return false };
    chosen == damaged && chosen_zcc == damaged_zcc
}

/// Deals the recorded damage amount from the damaged permanent to each other creature and each player.
fn deal_arcbond_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage <= 0 {
        return Some(());
    }
    let Some(&Target::Obj(source_id)) = cx.item.targets.first().and_then(|ts| ts.first()) else {
        return Some(());
    };
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != source_id && game.has_type(o, CardType::Creature))
        .collect();
    let players: Vec<Seat> = (0..game.seats()).collect();
    for o in others {
        if game.obj(o).zone == Zone::Battlefield {
            deal_damage(game, source_id, Target::Obj(o), damage, false);
        }
    }
    for p in players {
        deal_damage(game, source_id, Target::Player(p), damage, false);
    }
    Some(())
}
