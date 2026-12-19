//! Scientist Supreme of A.I.M.: "Pay 2 life: Copy target activated or triggered ability you control from an artifact
//! source. You may choose new targets for the copy. Activate only during your turn and only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ArtifactSourcePredicate", artifact_source)];

/// `ArtifactSourcePredicate`: the ability's source object is an artifact (`game.has_type`, matching the engine's
/// `creature_source` and `enchantment_source` checks).
fn artifact_source(game: &Game, _: Seat, _: Option<ObjId>, id: ObjId) -> bool {
    game.has_type(id, CardType::Artifact)
}
