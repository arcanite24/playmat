//! Odric, Master Tactician: "First strike. Whenever Odric, Master Tactician and at least three other creatures
//! attack, you choose which creatures block this combat and how those creatures block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OdricMasterTactician.OdricMasterTacticianTriggeredAbility",
    "new AttacksWithCreaturesTriggeredAbility(new ChooseBlockersEffect(Duration.EndOfCombat), 4)",
    odric_attacking,
)];

/// True when Odric itself is among the attacking creatures this combat.
fn odric_attacking(game: &Game, item: &StackItem) -> bool {
    game.combat_groups.iter().any(|g| g.left.is_none() && g.attacker == item.card)
}
