//! Nemesis of Reason: "Whenever Nemesis of Reason attacks, defending player mills ten cards."

use super::*;

/// `AttacksTriggeredAbility` with `SetTargetPointer.PLAYER` sets the target pointer to the defending player.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NemesisOfReason.NemesisOfReasonTriggeredAbility",
    "new AttacksTriggeredAbility($0, false, null, SetTargetPointer.PLAYER)",
    any_batch,
)];
