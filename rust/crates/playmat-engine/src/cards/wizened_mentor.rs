//! Wizened Mentor: "Whenever an opponent activates an ability of a permanent that isn't a mana ability, you create
//! a 1/1 white Zombie creature token. This ability triggers only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "WizenedMentor.WizenedMentorTriggeredAbility",
    "new ActivateAbilityTriggeredAbility(new CreateTokenEffect(new ZombieWhiteToken()), StaticFilters.FILTER_SPELL_OR_ABILITY, SetTargetPointer.NONE).setTriggersLimitEachTurn(1)",
    opponent_permanent_ability,
)];

fn opponent_permanent_ability(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(stack_item) = game.stack.last() else {
        return false;
    };
    stack_item.controller != item.controller
        && stack_item.ability.is_some()
        && game.obj(stack_item.card).zone == Zone::Battlefield
}
