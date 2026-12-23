//! Sakashima's Will: "Choose one. If you control a commander as you cast this spell, you may choose both.
//! - Target opponent chooses a creature they control. You gain control of it.
//! - Choose a creature you control. Each other creature you control becomes a copy of that creature until end of
//!   turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SakashimasWill.SakashimasWillStealEffect", apply),
    Handler::effect("SakashimasWill.SakashimasWillCopyEffect", apply_copy),
];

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

/// Choose a creature you control. Each other creature you control becomes a copy of it until end of turn.
fn apply_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let my_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if my_creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &my_creatures, 1, 1)?;
    let Some(&picked) = chosen.first() else {
        return Some(());
    };
    if game.obj(picked).zone != Zone::Battlefield {
        return Some(());
    }
    let copy = game.obj(picked).copiable();
    for other in my_creatures {
        if other != picked && game.obj(other).zone == Zone::Battlefield {
            become_copy_until_end_of_turn(game, other, copy.clone());
        }
    }
    Some(())
}
