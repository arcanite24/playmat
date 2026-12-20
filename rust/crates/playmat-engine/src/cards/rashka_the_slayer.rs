//! Rashka the Slayer: "Reach. Whenever Rashka the Slayer blocks one or more black creatures, Rashka gets +1/+2 until
//! end of turn."

use super::*;

/// Matches Java's `RashkaTheSlayerTriggeredAbility`: `BLOCKER_DECLARED` where this blocks a creature matching the
/// class's black creature `filter`.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RashkaTheSlayer.RashkaTheSlayerTriggeredAbility",
    "new BlocksCreatureTriggeredAbility($0, filter, false)",
    any_batch,
)];
