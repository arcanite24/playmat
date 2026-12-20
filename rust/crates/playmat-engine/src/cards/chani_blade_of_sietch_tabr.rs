//! Chani, Blade of Sietch Tabr: "Landfall - Whenever a land you control enters, put a +1/+1 counter on target
//! creature. If that land is a Desert, that creature gains vigilance, hexproof, and haste until end of turn."

use super::*;
use crate::card::AbilityDef;
use crate::state::Grant;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ChaniBladeOfSietchTabr.ChaniBladeOfSietchTabrDesertEffect", apply)];

/// If the land that entered is a Desert, the targeted creature gains vigilance, hexproof, and haste until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.item.entering else { return Some(()) };
    if !game.has_subtype(land, "Desert") {
        return Some(());
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    for ability in [AbilityDef::VigilanceAbility, AbilityDef::HexproofAbility, AbilityDef::HasteAbility] {
        Arc::make_mut(&mut game.grants).push(Grant {
            target,
            zcc,
            ability,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
