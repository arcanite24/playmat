//! Dockside Extortionist: "Create X Treasure tokens, where X is the number of artifacts and enchantments your
//! opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DocksideExtortionistValue", opponents_artifacts_and_enchantments)];

fn opponents_artifacts_and_enchantments(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|id| {
            let object = game.obj(**id);
            object.controller != you
                && (game.has_type(**id, CardType::Artifact) || game.has_type(**id, CardType::Enchantment))
        })
        .count() as i32
}
