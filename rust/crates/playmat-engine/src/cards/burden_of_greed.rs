//! Burden of Greed: "Target player loses 1 life for each tapped artifact they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("BurdenOfGreed.BurdenOfGreedCount", tapped_artifacts)];

/// The number of tapped artifacts controlled by the spell's target player.
fn tapped_artifacts(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(player)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first().and_then(|targets| targets.first()).copied())
    else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&id| {
            let object = game.obj(id);
            object.controller == player && object.tapped && game.has_type(id, CardType::Artifact)
        })
        .count() as i32
}
