//! Mana Maze: "Players can't cast spells that share a color with the spell most recently cast this turn."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "ManaMaze.ManaMazeEffect",
    Rule::CantCast(cant_cast),
)];

/// Blocks casting a spell that shares a color with the spell most recently cast this turn.
fn cant_cast(game: &Game, _cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    let Some(last) = game.watch.spells.last() else {
        return false;
    };
    let last_colors = game.colors(last.card);
    face.colors.iter().any(|c| last_colors.contains(c))
}
