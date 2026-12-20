//! Wave of Reckoning: "Each creature deals damage to itself equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WaveOfReckoning.WaveOfReckoningDamageEffect", apply)];

/// Every creature on the battlefield deals damage to itself equal to its power.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature))
        .collect();
    for creature in creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            let amount = game.power_toughness(creature).0;
            deal_damage(game, creature, Target::Obj(creature), amount, false);
        }
    }
    Some(())
}
