//! EMP Blast: "Exile target artifact. Tap all other artifacts."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EMPBlast.EMPBlastEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !game.obj(*id).phased_out && game.has_type(*id, CardType::Artifact))
        .collect();
    for artifact in artifacts {
        if game.obj(artifact).zone == Zone::Battlefield {
            tap(game, artifact);
        }
    }
    Some(())
}
