//! Ringsight: "The Ring tempts you. Search your library for a card that shares a color with a legendary creature
//! you control, reveal it, put it into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("Ringsight.RingsightPredicate", shares_color_with_legendary_creature)];

fn shares_color_with_legendary_creature(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let colors = game.colors(id);
    if colors.is_empty() {
        return false;
    }
    game.battlefield.iter().any(|&p| {
        game.obj(p).controller == you
            && game.has_type(p, CardType::Creature)
            && game.has_supertype(p, "LEGENDARY")
            && game.colors(p).iter().any(|c| colors.contains(c))
    })
}
