//! New Blood: "Gain control of target creature. Change the text of that creature by replacing all instances of one
//! creature type with Vampire."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("NewBlood.NewBloodEffect", apply)];

/// Permanently gains control of the targeted creature, then asks for a creature type and replaces it with Vampire
/// on that permanent's subtypes (matching XMage's ChangeCreatureTypeTargetEffect).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let before = game.obj(target).controller;
    game.control_changes.push(ControlChange { target, zcc, to: you, before, until: ControlUntil::Forever });
    set_controller(game, target, you);

    let q = Query::Choice { message: "Choose creature type to change to Vampire".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} has chosen the creature type: {}", log::player(you), chosen));
    }
    if game.obj(target).zone == Zone::Battlefield && game.obj(target).zcc == zcc && game.has_subtype(target, &chosen) {
        let def = Arc::make_mut(&mut game.obj_mut(target).def);
        def.subtypes.retain(|s| !s.eq_ignore_ascii_case(&chosen));
        if !def.subtypes.iter().any(|s| s == "Vampire") {
            def.subtypes.push("Vampire".into());
        }
    }
    Some(())
}
