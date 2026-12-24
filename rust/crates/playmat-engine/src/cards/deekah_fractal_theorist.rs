//! Deekah, Fractal Theorist: "Whenever you cast an instant or sorcery spell, create an X/X blue Fractal creature
//! token, where X is that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DeekahFractalTheoristValue", cast_spell_mana_value)];

fn cast_spell_mana_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|item| item.cast_spell)
        .map_or(0, |spell| game.obj(spell).def.mana_value() as i32)
}
