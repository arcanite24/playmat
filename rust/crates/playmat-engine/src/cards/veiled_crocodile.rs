//! Veiled Crocodile: "When a player has no cards in hand, if Veiled Crocodile is an enchantment, Veiled Crocodile
//! becomes a 4/4 Crocodile creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VeiledCrocodile.VeiledCrocodileStateTriggeredAbility",
    "StateTriggeredAbility",
    player_has_empty_hand_and_is_enchantment,
)];

fn player_has_empty_hand_and_is_enchantment(game: &Game, item: &StackItem) -> bool {
    game.obj(item.card).zone == Zone::Battlefield
        && game.has_type(item.card, CardType::Enchantment)
        && game.players.iter().any(|p| !p.lost && p.hand.is_empty())
}
