//! Bloodforged Battle-Axe: "Equipped creature gets +2/+0. Whenever equipped creature deals combat damage to a player,
//! create a token that's a copy of Bloodforged Battle-Axe. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BloodforgedBattleAxe.BloodforgedBattleAxeAbility",
    r#"new DealsDamageToAPlayerAttachedTriggeredAbility(new CreateTokenCopySourceEffect(), "equipped creature", false, false, true, TargetController.ANY)"#,
    any_batch,
)];
