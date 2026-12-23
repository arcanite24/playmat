//! Story Circle: "As Story Circle enters, choose a color. {W}: The next time a source of your choice of the chosen
//! color would deal damage to you this turn, prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ChosenColorPredicate.TRUE", matches_chosen_color)];

fn matches_chosen_color(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let Some(color) = super::hall_of_triumph::chosen_color(game, src) else { return false };
    game.colors(id).contains(&color)
}
