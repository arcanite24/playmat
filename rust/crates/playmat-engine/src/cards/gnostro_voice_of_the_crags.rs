//! Gnostro, Voice of the Crags: "{T}: Choose one. X is the number of spells you've cast this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("GnostroVoiceOfTheCrags.GnostroVoiceOfTheCragsValue", spells_cast)];

fn spells_cast(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).spells_cast as i32
}
