//! Infiltrator's Magemark: "Enchant creature. Creatures you control that are enchanted get +1/+1 and can't be blocked
//! except by creatures with defender."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "InfiltratorsMagemark.InfiltratorsMagemarkCantBeBlockedAllEffect",
    applies,
    &[Restrict::CantBeBlocked(cant_be_blocked)],
)
.args(&["filter", "while_on_battlefield"])];

/// Enchanted creatures matching the filter
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.matches(game, 0, id)
}

/// Can't be blocked except by creatures with defender
fn cant_be_blocked(game: &Game, _cx: &StaticCx, _attacker: ObjId, blocker: ObjId) -> bool {
    !game.has_ability(blocker, &AbilityDef::DefenderAbility)
}
