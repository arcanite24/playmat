//! Foundry Helix: "As an additional cost to cast this spell, sacrifice a permanent. Foundry Helix deals 4 damage to
//! any target. If the sacrificed permanent was an artifact, you gain 4 life."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("FoundryHelix.FoundryHelixCondition", sacrificed_artifact)];

fn sacrificed_artifact(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.resolving_item
        .as_ref()
        .is_some_and(|item| item.sacrificed.iter().any(|&o| game.has_type(o, CardType::Artifact)))
}
