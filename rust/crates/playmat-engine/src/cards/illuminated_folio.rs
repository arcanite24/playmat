//! Illuminated Folio: "{1}, {T}, Reveal two cards from your hand that share a color: Draw a card."
//! (`IlluminatedFolioTarget`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "IlluminatedFolio.IlluminatedFolioTarget",
    "new TargetCardInHand(2, new FilterCard(\"cards from your hand that share a color\"))",
    shares_color,
)];

fn shares_color(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let colors = game.colors(id);
    if colors.is_empty() {
        return false;
    }
    if game.chosen_before.is_empty() {
        return true;
    }
    game.chosen_before.iter().any(|t| {
        if let Target::Obj(other) = *t {
            game.colors(other).iter().any(|c| colors.contains(c))
        } else {
            false
        }
    })
}
