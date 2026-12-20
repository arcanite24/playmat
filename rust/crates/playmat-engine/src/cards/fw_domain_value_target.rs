//! `DomainValue.TARGET`: number of basic land types among lands the target player controls.
//! Reads the first target player from `Game::resolving_item`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DomainValue.TARGET", domain_target)];

fn domain_target(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(p)) =
        game.resolving_item.as_ref().and_then(|i| i.targets.first()?.first().copied())
    else {
        return 0;
    };
    ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .filter(|t| {
            game.battlefield
                .iter()
                .any(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Land) && game.has_subtype(id, t))
        })
        .count() as i32
}
