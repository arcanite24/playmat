//! Savage Alliance: Escalate {1}. Choose one or more: creatures target player controls gain trample until end of
//! turn; Savage Alliance deals 2 damage to target creature; Savage Alliance deals 1 damage to each creature target
//! opponent controls.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SavageAlliance.SavageAllianceGainTrampleEffect", gain_trample),
    Handler::effect("SavageAlliance.SavageAllianceDamageEffect", deal_each_damage),
];

/// Grants trample until end of turn to each creature the target player controls as this mode resolves.
fn gain_trample(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    for id in Arc::clone(&game.battlefield).iter().copied() {
        if game.obj(id).controller == player && game.has_type(id, CardType::Creature) {
            grant(game, id, &AbilityDef::TrampleAbility);
        }
    }
    Some(())
}

/// Deals 1 damage from this spell to each creature the target opponent controls.
fn deal_each_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == player && game.has_type(*id, CardType::Creature))
        .collect();
    for creature in creatures {
        deal_damage(game, cx.source_id(), Target::Obj(creature), 1, false);
    }
    Some(())
}
