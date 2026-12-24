//! Pentarch Paladin: "As Pentarch Paladin enters, choose a color. {W}{W}, {T}: Destroy target permanent of the
//! chosen color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "PentarchPaladin.PentarchPaladinAdjuster",
    "new TargetPermanent()",
    matches_chosen_color,
)];

fn matches_chosen_color(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let Some(color) = super::hall_of_triumph::chosen_color(game, src) else {
        return false;
    };
    game.colors(id).contains(&color)
}
