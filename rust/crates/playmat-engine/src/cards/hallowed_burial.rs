//! Hallowed Burial: "Put all creatures on the bottom of their owners' libraries."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HallowedBurial.HallowedBurialEffect", apply)];

/// Puts every active creature permanent on the bottom of its owner's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !game.obj(*id).phased_out && game.has_type(*id, CardType::Creature))
        .collect();
    for creature in creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            to_library(game, creature, false);
        }
    }
    Some(())
}
