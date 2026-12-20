//! Font of Mythos: "At the beginning of each player's draw step, that player draws two additional cards."

use super::*;

/// `DRAW_STEP_PRE` of any player, pointing at that player: the base trigger says all of it.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FontOfMythos.FontOfMythosAbility",
    "new BeginningOfDrawTriggeredAbility(TargetController.ANY, new DrawCardTargetEffect(2), false)",
    any_batch,
)];
