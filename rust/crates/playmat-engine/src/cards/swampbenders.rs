//! Swampbenders: "Swampbenders's power and toughness are each equal to the number of Swamps on the battlefield. Lands
//! you control are Swamps in addition to their other types."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Swampbenders.SwampbendersEffect",
    controlled_land,
    Layer::Type(add_swamp),
)
.and_layers(&[Layer::Ability(black_mana)])];

/// Matches lands you control on the battlefield while Swampbenders remains on the battlefield.
fn controlled_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Land)
}

/// Adds the Swamp subtype (layer 4).
fn add_swamp(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Swamp".into()]
}

/// Grants "{T}: Add {B}." for the Swamp basic land type.
fn black_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
