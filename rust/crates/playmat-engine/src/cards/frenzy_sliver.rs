//! Frenzy Sliver: "All Sliver creatures have frenzy 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FrenzySliver.FrenzyAbility",
    "new AttacksAndIsNotBlockedTriggeredAbility(new BoostSourceEffect(1, 0, Duration.EndOfTurn))",
    any_batch,
)];
