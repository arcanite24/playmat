//! Hidden Predators: "When an opponent controls a creature with power 4 or greater, if Hidden Predators is an
//! enchantment, Hidden Predators becomes a 4/4 Beast creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "HiddenPredators.HiddenPredatorsStateTriggeredAbility",
    "StateTriggeredAbility",
    check,
)];

fn check(game: &Game, item: &StackItem) -> bool {
    if game.obj(item.card).zone != Zone::Battlefield || !game.has_type(item.card, CardType::Enchantment) {
        return false;
    }
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    game.battlefield.iter().any(|&id| {
        game.obj(id).controller != item.controller
            && game.has_type(id, CardType::Creature)
            && game.power_toughness(id).0 >= 4
    })
}
