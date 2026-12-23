//! Electryte: "Whenever Electryte deals combat damage to defending player, it deals damage equal to its power to
//! each blocking creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Electryte.ElectryteTriggeredAbility",
        "new DealsCombatDamageToAPlayerTriggeredAbility(new ElectryteEffect(), false)",
        check_defending_player,
    ),
    Handler::effect("Electryte.ElectryteEffect", apply),
];

/// Matches combat damage dealt to the player this creature is currently attacking.
fn check_defending_player(game: &Game, item: &StackItem) -> bool {
    let Some(defender) = game.obj(item.card).attacking else {
        return false;
    };
    let hit = item.targets.first().and_then(|g| g.first()).and_then(|t| match t {
        Target::Player(p) => Some(*p),
        Target::Obj(_) => None,
    });
    hit.is_none_or(|p| p == defender)
}

/// Deals damage equal to Electryte's power to each blocking creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = game.power_toughness(cx.source_id()).0;
    if amount <= 0 {
        return Some(());
    }
    let blockers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && !game.obj(o).blocking.is_empty())
        .collect();
    for b in blockers {
        if game.obj(b).zone == Zone::Battlefield {
            deal_damage(game, cx.source_id(), Target::Obj(b), amount, false);
        }
    }
    Some(())
}
