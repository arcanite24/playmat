//! Murderous Spoils: "Destroy target nonblack creature. It can't be regenerated. You gain control of all Equipment
//! that was attached to it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("MurderousSpoils.MurderousSpoilsEffect", apply)];

/// Permanently gains control of all Equipment attached to the target creature, then destroys it (it can't be
/// regenerated).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let equipment: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.attached(o) == Some(target) && game.has_subtype(o, "Equipment"))
        .collect();
    for p in equipment {
        let before = game.obj(p).controller;
        let zcc = game.obj(p).zcc;
        game.control_changes.push(ControlChange {
            target: p,
            zcc,
            to: you,
            before,
            until: ControlUntil::Forever,
        });
        if before != you {
            set_controller(game, p, you);
        }
    }
    destroy_with(game, target, false);
    Some(())
}
