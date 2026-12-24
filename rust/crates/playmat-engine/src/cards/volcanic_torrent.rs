//! Volcanic Torrent: "Cascade. Volcanic Torrent deals X damage to each creature and planeswalker your opponents
//! control, where X is the number of spells you've cast this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("VolcanicTorrent.VolcanicTorrentValue", spells_cast_this_turn)];

/// Counts how many spells `you` have cast this turn.
fn spells_cast_this_turn(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.spells.iter().filter(|s| s.caster == you).count() as i32
}
