//! Kusari-Gama: "Equipped creature has '{2}: This creature gets +1/+0 until end of turn.' Whenever equipped creature
//! deals damage to a blocking creature, Kusari-Gama deals that much damage to each other creature defending player
//! controls. Equip {3}"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "KusariGama.KusariGamaAbility",
        "new DealsDamageToACreatureAllTriggeredAbility(new KusariGamaDamageEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT_TARGET, false)",
        check,
    ),
    Handler::effect("KusariGama.KusariGamaDamageEffect", apply),
];

/// True when the damaged creature is blocking and the latest matching damage event came from the equipped creature.
fn check(game: &Game, item: &StackItem) -> bool {
    let equip = item.card;
    let Some((attached, att_zcc)) = game.obj(equip).attached_to else {
        return false;
    };
    let Some(Target::Obj(damaged)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let dmg_zcc = item.target_zcc.first().and_then(|g| g.first()).copied().unwrap_or(0);
    if game.obj(damaged).zone != Zone::Battlefield || game.obj(damaged).blocking.is_empty() {
        return false;
    }
    game.watch.damage.iter().rev().any(|d| {
        d.to == Target::Obj(damaged)
            && d.to_zcc == dmg_zcc
            && d.amount == item.x
            && d.source == attached
            && d.source_zcc == att_zcc
    })
}

/// Deals damage equal to the triggering damage amount to each other creature controlled by the damaged creature's
/// controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let Some(damaged) = cx.obj(0) else { return Some(()) };
    let defender = game.obj(damaged).controller;
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != damaged && game.obj(id).controller == defender && game.has_type(id, CardType::Creature))
        .collect();
    for id in targets {
        deal_damage(game, src, Target::Obj(id), amount, false);
    }
    Some(())
}
