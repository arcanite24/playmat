//! Favor of the Mighty: "Each creature with the greatest mana value has protection from each color."

use super::*;
use crate::card::{Color, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "FavorOfTheMighty.FavorOfTheMightyEffect",
    greatest_mana_value_creature,
    Layer::Ability(protection_from_all_colors),
)];

/// Matches every creature on the battlefield tied for the greatest mana value among creatures on the battlefield.
fn greatest_mana_value_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield
        || game.obj(id).zone != Zone::Battlefield
        || !game.has_type(id, CardType::Creature)
    {
        return false;
    }
    let Some(max_mv) = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature))
        .map(|p| game.obj(p).def.mana_value())
        .max()
    else {
        return false;
    };
    game.obj(id).def.mana_value() == max_mv
}

/// Grants protection from all five colors in Layer 6.
fn protection_from_all_colors(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let filter = Filter::of(vec![Pred::Or {
        xs: Color::ALL.iter().copied().map(|c| Pred::Color { c }).collect(),
    }]);
    vec![AbilityDef::ProtectionAbility { filter, permanent_only: false }]
}
