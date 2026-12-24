//! Lurking Jackals: "When an opponent has 10 or less life, if Lurking Jackals is an enchantment, it becomes a 3/2
//! Jackal creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LurkingJackals.LurkingJackalsStateTriggeredAbility",
    "StateTriggeredAbility",
    opponent_at_most_ten_and_enchantment,
)
.effects(&[
    "new BecomesCreatureSourceEffect(new CreatureToken(3, 2, \"3/2 Jackal creature\", SubType.JACKAL), null, Duration.Custom)",
])];

/// State trigger with intervening "if this is an enchantment": checks both conditions on trigger, and rechecks the
/// enchantment condition on resolution.
fn opponent_at_most_ten_and_enchantment(game: &Game, item: &StackItem) -> bool {
    if game.obj(item.card).zone != Zone::Battlefield || !game.has_type(item.card, CardType::Enchantment) {
        return false;
    }
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    (0..game.seats()).any(|s| s != item.controller && game.player(s).life <= 10)
}
