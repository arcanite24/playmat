//! Renegade Bull: "Trample. Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of
//! turn, where X is that spell's mana value. Whenever this creature attacks, exile up to one target instant or sorcery
//! card from your graveyard and copy it. You may cast the copy without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("RenegadeBull.RenegadeBullValue", spell_mv)];

/// Returns the triggering spell's mana value.
fn spell_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|r| r.cast_spell)
        .map_or(0, |s| game.obj(s).def.mana_value() as i32)
}
