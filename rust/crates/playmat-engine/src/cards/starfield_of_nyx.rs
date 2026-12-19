//! Starfield of Nyx: "At the beginning of your upkeep, you may return target enchantment card from your graveyard to
//! the battlefield. As long as you control five or more enchantments, each other non-Aura enchantment you control is a
//! creature in addition to its other types and has base power and base toughness each equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("StarfieldOfNyx.StarfieldOfNyxEffect", affects, Layer::CardType(creature_type))
        .and_layers(&[Layer::SetPt(mana_value_pt)]),
];

/// Each other non-Aura enchantment you control on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && id != cx.source
        && game.has_type(id, CardType::Enchantment)
        && !game.has_subtype(id, "Aura")
}

/// Layer 4: adds the creature card type if it isn't already a creature and isn't an Aura.
fn creature_type(game: &Game, _cx: &StaticCx, id: ObjId) -> Vec<CardType> {
    if !game.has_type(id, CardType::Creature) && !game.has_subtype(id, "Aura") {
        vec![CardType::Creature]
    } else {
        Vec::new()
    }
}

/// Layer 7b: sets base power and base toughness each equal to its mana value.
fn mana_value_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
