//! Mana Cannons: "Whenever you cast a multicolored spell, Mana Cannons deals X damage to any target, where X is the
//! number of colors that spell is."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "ManaCannons.ManaCannonsSpellValue",
    spell_color_count,
)];

/// Returns the number of colors of the spell that triggered the resolving spell-cast trigger.
fn spell_color_count(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return 0;
    };
    game.colors(spell).len() as i32
}
