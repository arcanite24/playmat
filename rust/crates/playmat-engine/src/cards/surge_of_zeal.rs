//! Surge of Zeal: "Radiance - Target creature and each other creature that shares a color with it gain haste until
//! end of turn."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurgeOfZeal.SurgeOfZealEffect", apply)];

/// Grants haste until end of turn to the target creature and every other creature sharing a color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    if colors.is_empty() {
        return Some(());
    }
    let affected: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.has_type(id, CardType::Creature) && game.colors(id).iter().any(|c| colors.contains(c))
        })
        .collect();
    for id in affected {
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
