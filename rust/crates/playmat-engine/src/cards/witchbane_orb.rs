//! Witchbane Orb: "When Witchbane Orb enters the battlefield, destroy all Curses attached to you. You have
//! hexproof."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WitchbaneOrb.WitchbaneOrbEffect", apply)];

/// Destroys all Curse permanents attached to the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.attached_to_player == Some(you) && game.has_subtype(id, "Curse")
        })
        .collect();
    for curse in to_destroy {
        if game.obj(curse).zone == Zone::Battlefield {
            destroy(game, curse);
        }
    }
    Some(())
}
