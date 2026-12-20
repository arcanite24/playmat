//! Task Mage Assembly: "When there are no creatures on the battlefield, sacrifice Task Mage Assembly. {2}: Task Mage
//! Assembly deals 1 damage to target creature. Any player may activate this ability, but only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TaskMageAssembly.TaskMageAssemblyStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT_CREATURE, ComparisonType.EQUAL_TO, 0, new SacrificeSourceEffect())",
    no_creatures,
)];

/// Matches `TaskMageAssemblyStateTriggeredAbility.checkTrigger`: there are no creatures on the battlefield (the base
/// trigger checks that the controller controls none; this also verifies no opponent controls any). Checked when
/// triggered only, since state triggers do not have an intervening "if".
fn no_creatures(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.battlefield.iter().all(|id| !game.has_type(*id, CardType::Creature))
}
