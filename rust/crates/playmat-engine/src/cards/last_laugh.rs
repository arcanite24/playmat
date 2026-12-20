//! Last Laugh: "Whenever a permanent other than Last Laugh is put into a graveyard from the battlefield, Last Laugh
//! deals 1 damage to each creature and each player. When no creatures are on the battlefield, sacrifice Last Laugh."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LastLaugh.LastLaughStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT_CREATURE, ComparisonType.EQUAL_TO, 0, new SacrificeSourceEffect())",
    no_creatures,
)];

/// State trigger: the base fires when you control no creatures, and this narrows it to no creatures on the
/// battlefield at all. Returns true on resolution (CR 603.8 state triggers have no intervening-if clause).
fn no_creatures(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    !game.battlefield.iter().any(|&id| game.has_type(id, CardType::Creature))
}
