//! Infiltration Lens: "Whenever equipped creature becomes blocked by a creature, you may draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "InfiltrationLens.EquippedBecomesBlockedTriggeredAbility",
    "new BecomesBlockedAttachedTriggeredAbility($0, $1)",
    any_batch,
)];
