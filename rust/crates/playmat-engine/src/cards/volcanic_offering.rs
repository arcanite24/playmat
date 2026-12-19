//! Volcanic Offering: "Destroy target nonbasic land you don't control and target nonbasic land of an opponent's choice
//! you don't control. Volcanic Offering deals 7 damage to target creature you don't control and 7 damage to target
//! creature of an opponent's choice you don't control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VolcanicOffering.VolcanicOfferingEffect", apply)];

/// Destroys the first two targeted lands and deals 7 damage to the last two targeted creatures.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for idx in [0usize, 1] {
        if let Some(perm) = cx.obj(idx) {
            if game.obj(perm).zone == Zone::Battlefield {
                destroy(game, perm);
            }
        }
    }
    for idx in [2usize, 3] {
        if let Some(perm) = cx.obj(idx) {
            if game.obj(perm).zone == Zone::Battlefield {
                deal_damage(game, cx.source_id(), Target::Obj(perm), 7, false);
            }
        }
    }
    Some(())
}
