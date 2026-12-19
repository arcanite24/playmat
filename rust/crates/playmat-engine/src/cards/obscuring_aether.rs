//! Obscuring Aether: "Face-down creature spells you cast cost {1} less to cast. {1}{G}: Turn Obscuring Aether face
//! down. (It becomes a 2/2 creature.)"

use super::*;
use crate::card::{AbilityDef, FaceDown, ManaCost};
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "ObscuringAether.FaceDownSpellsCostReductionControllerEffect",
        CostKind::Reduce,
        face_down_creature_spell,
        reduce_cost,
    )
    .args(&["int"]),
    Handler::effect("ObscuringAether.BecomesFaceDownCreatureEffect", turn_face_down).args(&["text", "text"]),
];

/// Face-down creature spells you cast (morph or disguise cast face down).
fn face_down_creature_spell(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && of.face.is(CardType::Creature)
        && of.face.name.is_empty()
        && of.face.abilities.iter().any(|a| matches!(a, AbilityDef::TurnFaceUpAbility { .. }))
}

/// Reduces the generic mana cost by the constructor's integer argument.
fn reduce_cost(_: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let amount = cx.arg_int(0).unwrap_or(1).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(amount);
}

/// Turns Obscuring Aether face down into a 2/2 colorless creature with no name, subtypes, mana cost, or abilities
/// (`BecomesFaceDownCreatureEffect(Duration.Custom, FaceDownType.MANUAL)`).
fn turn_face_down(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(id).face_down {
        return Some(());
    }
    let full = game.obj(id).def.clone();
    let def = full.face_down(FaceDown::Morph);
    let o = game.obj_mut(id);
    if o.face_up.is_none() {
        o.face_up = Some(full);
    }
    o.face_down = true;
    o.face_down_as = None;
    o.def = Arc::new(def);
    Some(())
}
