//! Opal Avenger: "When you have 10 or less life, if Opal Avenger is an enchantment, Opal Avenger
//! becomes a 3/5 Soldier creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OpalAvenger.OpalAvengerStateTriggeredAbility",
    r#"new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT, ComparisonType.OR_GREATER, 0, new BecomesCreatureSourceEffect(new CreatureToken(3, 5, "3/5 Soldier creature", SubType.SOLDIER), null, Duration.Custom))"#,
    check,
)];

fn check(game: &Game, t: &StackItem) -> bool {
    if game.obj(t.card).zone != Zone::Battlefield || !game.has_type(t.card, CardType::Enchantment) {
        return false;
    }
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.player(t.controller).life <= 10
}
