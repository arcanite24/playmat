//! Sword of Feast and Famine: "Equipped creature gets +2/+2 and has protection from black and from green. Whenever
//! equipped creature deals combat damage to a player, that player discards a card and you untap all lands you
//! control. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SwordOfFeastAndFamine.SwordOfFeastAndFamineAbility",
    r#"new DealsDamageToAPlayerAttachedTriggeredAbility(new DiscardTargetEffect(1), "equipped creature", false, true, true, TargetController.ANY)"#,
    any_batch,
)];
