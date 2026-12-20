//! Unexplained Absence: "For each player, exile up to one target nonland permanent that player controls. For each
//! permanent exiled this way, its controller cloaks the top card of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnexplainedAbsence.UnexplainedAbsenceEffect", apply)];

/// Exiles each targeted nonland permanent still on the battlefield, then each distinct controller of those
/// permanents cloaks the top card of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut perms: Vec<ObjId> = Vec::new();
    for group in cx.legal {
        for t in group {
            if let Target::Obj(o) = *t {
                if game.obj(o).zone == Zone::Battlefield && !perms.contains(&o) {
                    perms.push(o);
                }
            }
        }
    }
    let mut controllers: Vec<Seat> = Vec::new();
    for &p in &perms {
        let ctrl = game.obj(p).controller;
        if !controllers.contains(&ctrl) {
            controllers.push(ctrl);
        }
    }
    for p in perms {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    for ctrl in controllers {
        if game.player(ctrl).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(ctrl).library.iter().take(1).copied().collect();
        if !top.is_empty() {
            manifest(game, d, ctrl, &top, true);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
