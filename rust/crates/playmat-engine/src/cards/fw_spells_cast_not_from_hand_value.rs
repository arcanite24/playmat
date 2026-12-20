//! `SpellsCastNotFromHandValue`: number of spells you have cast this turn from anywhere
//! other than your hand (`SpellsCastNotFromHandWatcher`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("SpellsCastNotFromHandValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.spells.iter().filter(|s| s.caster == you && s.from != Some(Zone::Hand)).count() as i32
}
