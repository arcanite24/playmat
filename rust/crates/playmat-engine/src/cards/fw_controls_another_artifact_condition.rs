//! `ControlsAnotherArtifactCondition`: you control another artifact besides the source.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ControlsAnotherArtifactCondition", check)];

fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    game.battlefield.iter().any(|&id| {
        id != source && game.obj(id).controller == you && game.has_type(id, CardType::Artifact)
    })
}
