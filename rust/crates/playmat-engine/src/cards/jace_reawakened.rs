//! Jace Reawakened:
//! - "You can't cast this spell during your first, second, or third turns of the game."
//!   (`CantCastDuringFirstThreeTurnsEffect`)
//! - "+1: Draw a card, then discard a card."
//! - "+1: You may exile a nonland card with mana value 3 or less from your hand. If you do, it becomes plotted."
//! - "-6: Until end of turn, whenever you cast a spell, copy it. You may choose new targets for the copy."
//!   (`JaceReawakenedDelayedTriggeredAbility`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("CantCastDuringFirstThreeTurnsEffect", Rule::CantCast(cant_cast)).in_any_zone(),
    Handler::trigger(
        "JaceReawakened.JaceReawakenedDelayedTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CopyTargetStackObjectEffect(true), new FilterSpell(), false, SetTargetPointer.SPELL)",
        any_spell,
    ),
];

/// `CantCastDuringFirstThreeTurnsEffect`: you can't cast this spell during your first, second, or third turns of the
/// game (approximated from `game.turn` and `game.seats()`, since `Player` does not track an individual turn counter).
fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _: &CardDef) -> bool {
    id == cx.source
        && game.active == Some(cx.controller)
        && game.turn.saturating_sub(1) / (game.seats().max(1) as u32) < 3
}

/// Any spell you cast (`new FilterSpell()`, `SetTargetPointer.SPELL`): the base trigger is all of it.
fn any_spell(_: &Game, _: &StackItem) -> bool {
    true
}
