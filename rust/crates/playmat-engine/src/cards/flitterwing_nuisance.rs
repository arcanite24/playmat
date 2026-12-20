//! Flitterwing Nuisance: "{2}{U}, Remove a counter from this creature: Whenever a creature you control deals combat
//! damage to a player or planeswalker this turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FlitterwingNuisance.FlitterwingNuisanceTriggeredAbility",
    "new DealsCombatDamageToAPlayerOrPlaneswalkerTriggeredAbility(new DrawCardSourceControllerEffect(1), false)",
    controlled_creature_dealt_combat_damage,
)];

/// Delayed trigger check for combat damage dealt by a creature you control to a player or planeswalker.
/// Java checks this only in `checkTrigger`, so it holds on resolution.
fn controlled_creature_dealt_combat_damage(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(damaging) = item.entering else { return false };
    let o = game.obj(damaging);
    o.zone == Zone::Battlefield && game.has_type(damaging, CardType::Creature) && o.controller == item.controller
}
