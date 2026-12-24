//! Emissary of Despair: "Whenever Emissary of Despair deals combat damage to a player, that player loses 1 life for
//! each artifact they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("EmissaryOfDespairCount", artifacts_of_damaged_player)];

fn artifacts_of_damaged_player(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let player = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.targets.first())
        .and_then(|targets| targets.first())
        .and_then(|target| match target {
            Target::Player(seat) => Some(*seat),
            Target::Obj(_) => None,
        });
    player.map_or(0, |seat| {
        game.battlefield
            .iter()
            .filter(|id| game.obj(**id).controller == seat && game.has_type(**id, CardType::Artifact))
            .count() as i32
    })
}
