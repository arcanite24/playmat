//! Ghazban Ogre: "At the beginning of your upkeep, if a player has more life than each other player, the player with
//! the most life gains control of Ghazban Ogre."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("GhazbanOgre.GhazbanOgreEffect", apply)];

/// Gives control of this permanent to the unique player with the highest life total, if different from its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let mut best: Option<Seat> = None;
    let mut best_life = i32::MIN;
    let mut tie = false;
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let life = game.player(p).life;
        if life > best_life {
            best_life = life;
            best = Some(p);
            tie = false;
        } else if life == best_life {
            tie = true;
        }
    }
    if let Some(new_ctrl) = best {
        if !tie && new_ctrl != you {
            let zcc = game.obj(src).zcc;
            let before = game.obj(src).controller;
            game.control_changes.push(ControlChange {
                target: src,
                zcc,
                to: new_ctrl,
                before,
                until: ControlUntil::Forever,
            });
            set_controller(game, src, new_ctrl);
            refresh_control(game);
        }
    }
    Some(())
}
