//! Captivating Vampire: "Other Vampire creatures you control get +1/+1. Tap five untapped Vampires you control:
//! Gain control of target creature. It becomes a Vampire in addition to its other types."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CaptivatingVampire.CaptivatingVampireEffect",
    affects,
    Layer::Type(add_vampire),
)
.lasting()
.on_start(gain_control)];

fn gain_control(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.target_obj(game, 0) else {
        return Some(Vec::new());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let before = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    game.control_changes.push(ControlChange {
        target,
        zcc,
        to: cx.controller,
        before,
        until: ControlUntil::Forever,
    });
    if before != cx.controller {
        set_controller(game, target, cx.controller);
    }
    refresh_control(game);
    Some(vec![(Target::Obj(target), zcc)])
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn add_vampire(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Vampire".to_string()]
}
