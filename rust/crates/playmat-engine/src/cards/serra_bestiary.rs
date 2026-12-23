//! Serra Bestiary: "Enchanted creature can't attack or block, and its activated abilities with {T} in their costs
//! can't be activated."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "SerraBestiary.SerraBestiaryRuleModifyingEffect",
    Rule::CantActivate(cant_activate),
)];

fn cant_activate(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, index: usize) -> bool {
    if game.attached(cx.source) != Some(id) || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let Some(ab) = game.obj(id).def.abilities.get(index) else {
        return false;
    };
    ab.activated()
        .is_some_and(|(_, _, _, cost, _)| cost.iter().any(|c| matches!(c, CostDef::TapSourceCost)))
}
