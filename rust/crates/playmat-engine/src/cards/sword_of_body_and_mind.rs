//! Sword of Body and Mind: "Equipped creature gets +2/+2 and has protection from green and from blue. Whenever
//! equipped creature deals combat damage to a player, you create a 2/2 green Wolf creature token and that player mills
//! ten cards. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SwordOfBodyAndMind.SwordOfBodyAndMindAbility",
    r#"new DealsDamageToAPlayerAttachedTriggeredAbility(new CreateTokenEffect(new WolfToken()), "equipped creature", false, true, true, TargetController.ANY)"#,
    any_batch,
)];
