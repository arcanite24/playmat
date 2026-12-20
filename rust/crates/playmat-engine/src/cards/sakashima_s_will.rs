//! Sakashima's Will: "Choose one. If you control a commander as you cast this spell, you may choose both.
//! - Target opponent chooses a creature they control. You gain control of it.
//! - Choose a creature you control. Each other creature you control becomes a copy of that creature until end of
//!   turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SakashimasWill.SakashimasWillStealEffect", apply)];

/// Has the target opponent choose a creature they control and gives the spell's controller permanent control of it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, opp, &possible, &possible, 1, 1, &rule)?;
    let Some(perm) = chosen.first().copied() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let before = game.obj(perm).controller;
    let zcc = game.obj(perm).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: perm,
        zcc,
        to: you,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != you {
        set_controller(game, perm, you);
    }
    refresh_control(game);
    Some(())
}
