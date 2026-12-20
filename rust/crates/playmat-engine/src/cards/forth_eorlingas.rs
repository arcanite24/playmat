//! Forth Eorlingas!: "Create X 2/2 red Human Knight creature tokens with trample and haste. Whenever one or more
//! creatures you control deal combat damage to one or more players this turn, you become the monarch."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ForthEorlingas.ForthEorlingasTriggeredAbility",
    "new OneOrMoreCombatDamagePlayerTriggeredAbility(new BecomesMonarchSourceEffect())",
    any_batch,
)];
