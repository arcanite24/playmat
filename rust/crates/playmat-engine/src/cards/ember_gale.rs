//! Ember Gale: "Creatures target player controls can't block this turn. Ember Gale deals 1 damage to each white and/or
//! blue creature that player controls."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmberGale.EmberGaleEffect", apply)];

/// Stops the target player's creatures from blocking this turn and deals 1 damage to each white and/or blue creature
/// they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == target_player
                && game.has_type(id, CardType::Creature)
        })
        .collect();
    for c in &creatures {
        grant(game, *c, &AbilityDef::CantBlockAbility);
    }
    let src = cx.source_id();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            let colors = game.colors(c);
            if colors.contains(&Color::W) || colors.contains(&Color::U) {
                deal_damage(game, src, Target::Obj(c), 1, false);
            }
        }
    }
    Some(())
}
