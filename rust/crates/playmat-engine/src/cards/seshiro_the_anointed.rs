//! Seshiro the Anointed: "Other Snake creatures you control get +2/+2. Whenever a Snake you control deals combat
//! damage to a player, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SeshiroTheAnointed.SeshiroTheAnointedAbility",
    r#"new DealsDamageToAPlayerAllTriggeredAbility(new DrawCardSourceControllerEffect(1), new FilterControlledPermanent(SubType.SNAKE, "a Snake you control"), true, SetTargetPointer.NONE, true)"#,
    any_batch,
)];
