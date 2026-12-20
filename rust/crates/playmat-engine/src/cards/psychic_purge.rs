//! Psychic Purge: "Psychic Purge deals 1 damage to any target. When a spell or ability an opponent controls causes you to
//! discard Psychic Purge, that player loses 5 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PsychicPurge.PsychicPurgeTriggeredAbility",
    "new DiscardedByOpponentTriggeredAbility(new LoseLifeOpponentsEffect(5))",
    any_batch,
)];
