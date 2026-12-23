//! Rebbec, Architect of Ascension: `RebbecArchitectOfAscensionPredicate` matches an object whose mana value equals
//! the mana value of an artifact controlled by the source permanent's controller.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "RebbecArchitectOfAscension.RebbecArchitectOfAscensionPredicate",
    matches_artifact_mv,
)];

fn matches_artifact_mv(game: &Game, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = source.map_or(you, |s| game.obj(s).controller);
    let mv = game.obj(id).def.mana_value();
    game.battlefield.iter().any(|&b| {
        game.obj(b).controller == ctrl
            && game.has_type(b, CardType::Artifact)
            && game.obj(b).def.mana_value() == mv
    })
}
