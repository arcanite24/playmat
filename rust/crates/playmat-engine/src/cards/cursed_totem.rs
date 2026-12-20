//! Cursed Totem: "Activated abilities of creatures can't be activated."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("CursedTotem.CursedTotemCantActivateEffect", Rule::CantUseActivatedAbilities(is_creature))];

/// Any creature permanent on the battlefield cannot have its activated abilities (including mana abilities) activated.
fn is_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Creature)
}
