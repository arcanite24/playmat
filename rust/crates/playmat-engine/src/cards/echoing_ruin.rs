//! Echoing Ruin: "Destroy target artifact and all other artifacts with the same name as that artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingRuin.EchoingRuinEffect", apply)];

/// Destroys target artifact and every other artifact on the battlefield sharing its name (skipping others if the
/// target is face down or has an empty name).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    let nameless = game.obj(target).face_down || name.is_empty();
    destroy(game, target);
    if !nameless {
        let others: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                p != target
                    && game.has_type(p, CardType::Artifact)
                    && !game.obj(p).face_down
                    && game.obj(p).name() == name
            })
            .collect();
        for p in others {
            destroy(game, p);
        }
    }
    Some(())
}
