//! Crystal, Inhuman Princess: "Whenever you cast a noncreature spell, Crystal deals X damage to each opponent,
//! where X is the number of colors that spell is."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CrystalInhumanPrincess.CrystalInhumanPrincessSpellValue", cast_spell_colors)];

fn cast_spell_colors(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|item| item.cast_spell)
        .map_or(0, |spell| game.obj(spell).def.colors.len() as i32)
}
