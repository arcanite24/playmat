//! Krosan Verge: "{2}, {T}, Sacrifice Krosan Verge: Search your library for a Forest card and a Plains card, put them
//! onto the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "KrosanVerge.KrosanVergeTarget",
    "new TargetPermanent(0, 2, StaticFilters.FILTER_CARD_LAND, false)",
    valid_forest_plains,
)];

fn valid_forest_plains(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let is_forest = game.has_subtype(id, "Forest");
    let is_plains = game.has_subtype(id, "Plains");
    if !is_forest && !is_plains {
        return false;
    }
    let Some((_, chosen)) = &game.searching else {
        return true;
    };
    match chosen.as_slice() {
        [] => true,
        [first] => {
            (game.has_subtype(*first, "Forest") && is_plains)
                || (game.has_subtype(*first, "Plains") && is_forest)
        }
        _ => false,
    }
}
