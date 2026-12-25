//! Awesome Presence: "Enchant creature. Enchanted creature can't be blocked unless defending player pays {3} for each
//! creature they control that's blocking it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("AwesomePresence.AwesomePresenceRestrictionEffect", Rule::BlockTax(block_tax)).args(&["text"])];

/// Taxes `{3}` for each creature blocking the enchanted creature.
fn block_tax(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: Option<ObjId>) -> Option<AttackBlockTax> {
    if attacker.is_some_and(|a| game.attached(cx.source) == Some(a)) {
        Some(AttackBlockTax::Mana("{3}".into(), None))
    } else {
        None
    }
}
