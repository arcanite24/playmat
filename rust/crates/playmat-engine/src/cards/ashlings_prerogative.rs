//! Ashling's Prerogative: "As Ashling's Prerogative enters, choose odd or even. Each creature with mana value of the
//! chosen quality has haste. Each creature without mana value of the chosen quality enters tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("AshlingsPrerogative.AshlingsPrerogativePredicate.WITH", with_mode),
    Handler::predicate("AshlingsPrerogative.AshlingsPrerogativePredicate.WITHOUT", without_mode),
];

fn matches_mode(game: &Game, source: Option<ObjId>, id: ObjId, want: bool) -> bool {
    let Some(src) = source else { return false };
    let marks = &game.obj(src).marks;
    let mv = game.obj(id).def.mana_value();
    if marks.iter().any(|m| m == "mode:odd") {
        (mv % 2 == 1) == want
    } else if marks.iter().any(|m| m == "mode:even") {
        mv.is_multiple_of(2) == want
    } else {
        false
    }
}

fn with_mode(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    matches_mode(game, source, id, true)
}

fn without_mode(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    matches_mode(game, source, id, false)
}
