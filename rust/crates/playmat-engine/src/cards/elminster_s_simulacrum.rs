//! Elminster's Simulacrum: "For each opponent, you create a token that's a copy of up to one target creature that
//! player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElminstersSimulacrum.ElminstersSimulacrumAdjusterEffect", apply)];

/// creates a token copy of each still-legal targeted creature
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx
        .legal
        .iter()
        .flat_map(|g| g.iter().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }))
        .collect();
    for perm in targets {
        if game.obj(perm).zone == Zone::Battlefield {
            token_copy(game, d, perm, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
