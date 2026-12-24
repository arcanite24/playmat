//! Exiled Doomsayer: morph costs cost {2} more.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("ExiledDoomsayer.ExiledDoomsayerEffect", CostKind::Increase, applies, increase)];

fn applies(_: &Game, _: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some_and(|ability| matches!(ability, AbilityDef::TurnFaceUpAbility { .. }))
        && of.face.abilities.iter().any(|ability| matches!(ability, AbilityDef::MorphAbility { disguise: false, .. }))
}

fn increase(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_add(2);
}
