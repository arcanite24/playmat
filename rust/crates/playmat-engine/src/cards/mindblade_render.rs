//! Mindblade Render: "Whenever your opponents are dealt combat damage, if any of that damage was dealt by a Warrior,
//! you draw a card and you lose 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MindbladeRender.MindbladeRenderTriggeredAbility",
    "new OneOrMoreCombatDamagePlayerTriggeredAbility(Zone.BATTLEFIELD, new DrawCardSourceControllerEffect(1, true), new FilterControlledPermanent(SubType.WARRIOR, \"Warrior\"), SetTargetPointer.PLAYER, false)",
    damaged_opponent,
)];

/// `DAMAGED_BATCH_FOR_PLAYERS` combat damage dealt by a Warrior you control (the base filter) to an opponent (the
/// player pointer); returns true on resolution so there is no intervening-if recheck.
fn damaged_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    matches!(
        item.targets.first().and_then(|ts| ts.first()),
        Some(Target::Player(p)) if *p != item.controller
    )
}
