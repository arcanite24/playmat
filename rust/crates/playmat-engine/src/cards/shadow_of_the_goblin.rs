//! Shadow of the Goblin: "Undying Vengeance: Whenever you play a land or cast a spell from anywhere other than your
//! hand, this enchantment deals 1 damage to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ShadowOfTheGoblin.ShadowOfTheGoblinTriggeredAbility",
    "new PlayLandOrCastSpellTriggeredAbility(new DamagePlayersEffect(1, TargetController.OPPONENT))",
    from_outside_hand,
)];

/// Matches Java's `ShadowOfTheGoblinTriggeredAbility.checkTrigger`: the land was played or the spell was cast
/// from any zone other than hand. No intervening-if recheck on resolution.
fn from_outside_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if let Some(land) = item.entering {
        return game.obj(land).entered_from.is_some_and(|z| z != Zone::Hand);
    }
    if let Some(spell) = item.cast_spell {
        return game.obj(spell).cast_from.is_some_and(|z| z != Zone::Hand);
    }
    false
}
