//! Enchanted Evening: "All permanents are enchantments in addition to their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "EnchantedEvening.EnchangedEveningEffect",
    is_permanent,
    Layer::CardType(add_enchantment),
)];

/// Matches every permanent on the battlefield while Enchanted Evening remains on the battlefield.
fn is_permanent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(id).zone == Zone::Battlefield
}

/// Adds the Enchantment card type in Layer 4.
fn add_enchantment(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Enchantment]
}
