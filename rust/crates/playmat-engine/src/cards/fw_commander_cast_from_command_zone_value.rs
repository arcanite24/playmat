//! `CommanderCastFromCommandZoneValue`: total number of times your commander(s) (excluding signature spells)
//! have been cast from the command zone this game (`CommanderPlaysCountWatcher`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CommanderCastFromCommandZoneValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let p = game.player(you);
    p.commander_casts
        .iter()
        .filter(|(c, _)| {
            let o = game.obj(*c);
            o.is_commander && !o.is_signature_spell && p.commanders.contains(c)
        })
        .map(|(_, n)| *n as i32)
        .sum()
}
