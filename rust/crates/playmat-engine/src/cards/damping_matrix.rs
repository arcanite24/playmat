//! Damping Matrix: "Activated abilities of artifacts and creatures can't be activated unless they're mana abilities."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("DampingMatrix.DampingMatrixEffect", Rule::CantActivate(artifact_or_creature))];

/// `ACTIVATE_ABILITY` of a non-mana activated ability on an artifact or creature permanent.
fn artifact_or_creature(game: &Game, _cx: &StaticCx, _seat: Seat, id: ObjId, _index: usize) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && (game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Creature))
}
