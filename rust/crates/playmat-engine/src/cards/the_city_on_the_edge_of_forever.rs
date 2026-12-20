//! The City on the Edge of Forever:
//! - Chapter I: "All artifacts and creatures phase out. Create a 0/1 white Human creature token with \"Permanents
//!   can't phase in.\""

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect(
        "TheCityOnTheEdgeOfForever.PhaseOutArtifactsAndCreaturesEffect",
        phase_out_artifacts_and_creatures,
    ),
    Handler::rule("Human01Token.CantPhaseInEffect", Rule::CantPhaseIn(cant_phase_in)),
];

/// Phases out all active artifacts and creatures on the battlefield.
fn phase_out_artifacts_and_creatures(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Creature))
        .collect();
    for id in perms {
        phase_out(game, id);
    }
    Some(())
}

/// Human01Token's static rule: permanents can't phase in.
fn cant_phase_in(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
