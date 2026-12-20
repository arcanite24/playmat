//! Gimli's Fury: "Target creature gets +3/+2 until end of turn. If it's legendary, it also gains trample until end of
//! turn."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("GimlisFury.GimlisFuryEffect", apply)];

/// Grants trample until end of turn to the target creature if it is legendary.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield && game.has_supertype(target, "LEGENDARY") {
        let zcc = game.obj(target).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target,
            zcc,
            ability: AbilityDef::TrampleAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
