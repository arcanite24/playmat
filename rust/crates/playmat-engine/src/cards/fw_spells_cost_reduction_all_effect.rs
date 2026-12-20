//! `SpellsCostReductionAllEffect(filter, amount[, upTo])`: reduces generic mana cost of matching
//! spells cast by any player (Arcane Melee). The `(int)` overload (Helm of Awakening) is not matched
//! because `card_handlers.py` cannot distinguish an `int` at arg 0 from a `FilterCard`, and `upTo = true`
//! (Urza's Filter) is rejected because `CostMod::apply` has no `Decider` for the interactive choice.

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "SpellsCostReductionAllEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.args(&["filter", "int", "one_of:false"])];

/// True for any spell (not an ability) whose face matches the declared spell filter.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && cx
            .filters
            .first()
            .is_some_and(|f| face_matches(game, f, of.seat, cx.source, of.card, of.face))
}

/// Reduces the spell's generic mana cost by `args[1]`.
fn reduce(_: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = cx.arg_int(1).unwrap_or(0).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
