//! Witch Hunt: "Players can't gain life. At the beginning of your upkeep, Witch Hunt deals 4 damage to you.
//! At the beginning of your end step, target opponent chosen at random gains control of Witch Hunt."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("WitchHunt.WitchHuntEffect", apply)];

/// Gives control of Witch Hunt to the targeted opponent indefinitely.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let before = game.obj(src).controller;
    if before != opp {
        game.control_changes.push(ControlChange {
            target: src,
            zcc,
            to: opp,
            before,
            until: ControlUntil::Forever,
        });
        game.obj_mut(src).controller = opp;
    }
    Some(())
}
