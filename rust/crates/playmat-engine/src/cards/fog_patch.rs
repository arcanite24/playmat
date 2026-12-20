//! Fog Patch: "Cast this spell only during the declare blockers step. Attacking creatures become blocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FogPatch.FogPatchEffect", apply)];

/// Marks every currently attacking creature on the battlefield as blocked.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let attacking: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.has_type(*o, CardType::Creature) && game.obj(*o).attacking.is_some())
        .collect();
    for a in attacking {
        if game.obj(a).zone == Zone::Battlefield {
            game.obj_mut(a).blocked = true;
        }
    }
    Some(())
}
