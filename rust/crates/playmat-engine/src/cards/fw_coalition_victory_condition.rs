//! `CoalitionVictoryCondition`: you control a land of each basic land type and a creature of each color.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("CoalitionVictoryCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let land_types = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    if !land_types.iter().all(|sub| {
        game.battlefield.iter().any(|&id| {
            game.obj(id).controller == you
                && game.has_type(id, CardType::Land)
                && game.has_subtype(id, sub)
        })
    }) {
        return false;
    }
    let colors = [Color::W, Color::U, Color::B, Color::R, Color::G];
    colors.iter().all(|c| {
        game.battlefield.iter().any(|&id| {
            game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && game.colors(id).contains(c)
        })
    })
}
