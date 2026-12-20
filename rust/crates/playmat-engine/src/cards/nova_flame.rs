//! Nova Flame: "Put X +1/+1 counters on target creature you control. It deals damage equal to its power to each other
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NovaFlame.NovaFlameEffect", apply)];

/// Has the target creature deal damage equal to its power (if positive) to every other creature on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(source_creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(source_creature).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(source_creature).0;
    if power < 1 {
        return Some(());
    }
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != source_creature && game.has_type(id, CardType::Creature))
        .collect();
    for creature in others {
        if game.obj(creature).zone == Zone::Battlefield {
            deal_damage(game, source_creature, Target::Obj(creature), power, false);
        }
    }
    Some(())
}
