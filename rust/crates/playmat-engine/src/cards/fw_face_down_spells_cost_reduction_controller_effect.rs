//! `FaceDownSpellsCostReductionControllerEffect`: "Face-down creature spells you cast cost {N} less to cast."
//! (Dream Chisel; Obscuring Aether has its own card-scoped handler; Kadena's two-argument watcher filter overload
//! is intentionally left unmatched by `.args(&["int"])`.)

use super::*;
use crate::card::{AbilityDef, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "FaceDownSpellsCostReductionControllerEffect",
    CostKind::Reduce,
    face_down_creature_spell,
    reduce_cost,
)
.args(&["int"])];

fn face_down_creature_spell(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && of.face.is(CardType::Creature)
        && of.face.name.is_empty()
        && of.face.abilities.iter().any(|a| matches!(a, AbilityDef::TurnFaceUpAbility { .. }))
}

fn reduce_cost(_game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let amount = cx.arg_int(0).unwrap_or(1).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(amount);
}
