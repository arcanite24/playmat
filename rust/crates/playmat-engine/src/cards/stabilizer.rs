//! Stabilizer: "Players can't cycle cards."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("Stabilizer.StabilizerEffect", Rule::CantActivate(is_cycling))];

/// `ACTIVATE_ABILITY` where the ability is a `CyclingAbility`
fn is_cycling(game: &Game, cx: &StaticCx, _: Seat, id: ObjId, index: usize) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && matches!(game.obj(id).def.abilities.get(index), Some(AbilityDef::CyclingAbility { .. }))
}
