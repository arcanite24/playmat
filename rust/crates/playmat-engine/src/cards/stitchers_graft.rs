//! Stitcher's Graft: "Whenever equipped creature attacks, it doesn't untap during its controller's next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "StitchersGraft.StitchersGraftTriggeredAbility",
    "new AttacksAttachedTriggeredAbility(new DontUntapInControllersNextUntapStepTargetEffect(), AttachmentType.EQUIPMENT, false, SetTargetPointer.PERMANENT)",
    always,
)];

/// The base `AttacksAttachedTriggeredAbility` already matches when the equipped creature attacks.
fn always(_game: &Game, _item: &StackItem) -> bool {
    true
}
