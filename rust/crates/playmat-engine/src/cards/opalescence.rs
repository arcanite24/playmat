//! Opalescence: "Each other non-Aura enchantment is a creature in addition to its other types and has base power and
//! base toughness each equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Opalescence.OpalescenceEffect",
    other_non_aura_enchantment,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::SetPt(mana_value_pt)])];

/// Matches every other non-Aura enchantment on the battlefield while Opalescence remains on the battlefield.
fn other_non_aura_enchantment(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Enchantment)
        && !game.has_subtype(id, "Aura")
}

/// Adds the Creature card type (layer 4).
fn add_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Sets base power and toughness each equal to the permanent's mana value (layer 7b).
fn mana_value_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
