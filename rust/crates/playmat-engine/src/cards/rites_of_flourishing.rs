//! Rites of Flourishing: "At the beginning of each player's draw step, that player draws an additional card. Each
//! player may play an additional land on each of their turns."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RitesOfFlourishing.RitesOfFlourishingAbility",
    "new BeginningOfDrawTriggeredAbility(TargetController.ANY, new DrawCardTargetEffect(1), false)",
    any_batch,
)];
