//! The Akroan War chapter III: "Each tapped creature deals damage to itself equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheAkroanWar.TheAkroanWarEffect", apply)];

/// Each tapped creature on the battlefield deals damage to itself equal to its power.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let tapped_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.obj(o).tapped)
        .collect();
    for creature in tapped_creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            let power = game.power_toughness(creature).0;
            deal_damage(game, creature, Target::Obj(creature), power, false);
        }
    }
    Some(())
}
