//! Sudden Substitution: "Split second. Exchange control of target noncreature spell and target creature. Then the
//! spell's controller may choose new targets for it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("SuddenSubstitution.SuddenSubstitutionEffect", apply)];

/// Exchanges control of the targeted noncreature spell on the stack and the targeted creature on the battlefield,
/// then lets the spell's new controller optionally choose new targets for it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(creature) = cx.obj(1) else { return Some(()) };
    let Some(at) = game.stack.iter().position(|s| s.card == spell && s.ability.is_none()) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let old_spell_ctrl = game.stack[at].controller;
    let old_creature_ctrl = game.obj(creature).controller;
    Arc::make_mut(&mut game.stack)[at].controller = old_creature_ctrl;
    game.obj_mut(spell).controller = old_creature_ctrl;
    if log::kept(game) {
        let line = format!("{} got control of {} spell.", log::player(old_creature_ctrl), game.obj(spell).name());
        log::inform(game, line);
    }
    if !choose_new_targets(game, d, at, old_creature_ctrl, false) {
        return None;
    }
    if old_spell_ctrl != old_creature_ctrl && game.obj(creature).zone == Zone::Battlefield {
        let zcc = game.obj(creature).zcc;
        game.control_changes.push(ControlChange {
            target: creature,
            zcc,
            to: old_spell_ctrl,
            before: old_creature_ctrl,
            until: ControlUntil::Forever,
        });
        set_controller(game, creature, old_spell_ctrl);
        refresh_control(game);
    }
    Some(())
}
