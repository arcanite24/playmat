//! An-Havva Constable: "An-Havva Constable's toughness is equal to 1 plus the number of green creatures on the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AnHavvaConstable.AnHavvaConstableEffect",
    is_source,
    Layer::SetToughness(green_creatures_plus_one),
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Returns 1 plus the number of green creatures on the battlefield.
fn green_creatures_plus_one(game: &Game, _cx: &StaticCx, _id: ObjId) -> i32 {
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| {
            game.obj(o).zone == Zone::Battlefield
                && game.has_type(o, CardType::Creature)
                && game.colors(o).contains(&Color::G)
        })
        .count() as i32;
    1 + count
}
