//! Komainu Battle Armor: "Whenever Komainu Battle Armor or equipped creature deals combat damage to a player, goad
//! each creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "KomainuBattleArmor.KomainuBattleArmorTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new KomainuBattleArmorEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, true)",
        check,
    ),
    Handler::effect("KomainuBattleArmor.KomainuBattleArmorEffect", apply),
];

/// True when the source of combat damage is Komainu Battle Armor itself or the creature it is attached to.
fn check(game: &Game, item: &StackItem) -> bool {
    let src = item.card;
    let Some((dealer, dealer_zcc)) = item.combat_damager else {
        return false;
    };
    if dealer == src {
        return true;
    }
    let obj = game.obj(src);
    if obj.zone == Zone::Battlefield {
        if let Some((att, zcc)) = obj.attached_to {
            return att == dealer && zcc == dealer_zcc;
        }
    }
    false
}

/// Goads each creature controlled by the player that was dealt combat damage.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player && game.has_type(id, CardType::Creature))
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    for (id, zcc) in creatures {
        game.goaded.push((id, zcc, you));
    }
    Some(())
}
