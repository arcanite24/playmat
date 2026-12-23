//! Thelon of Havenwood: `ThelonOfHavenwoodBoostEffect` gives each Fungus creature +1/+1 for each spore counter on it.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ThelonOfHavenwood.ThelonOfHavenwoodBoostEffect",
    affects,
    Layer::ModifyPt(delta),
)];

fn affects(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && game.has_subtype(id, "Fungus")
}

fn delta(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = game.obj(id).counter("spore");
    (n, n)
}
