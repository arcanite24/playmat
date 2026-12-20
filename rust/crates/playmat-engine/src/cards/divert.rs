//! Divert: "Change the target of target spell with a single target unless that spell's controller pays {2}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Divert.DivertEffect", apply)];

/// Lets the target spell's controller pay {2}; if they do not, the controller of Divert changes the spell's targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().position(|s| s.card == spell && s.ability.is_none() && s.delayed.is_none()) else {
        return Some(());
    };
    let spell_ctrl = game.stack[at].controller;
    let cost = ManaCost::parse("{2}").ok()?;
    if pay_mana(game, d, spell_ctrl, &cost) {
        return Some(());
    }
    if d.stopped() {
        return None;
    }
    if !choose_new_targets(game, d, at, you, true) {
        return None;
    }
    Some(())
}
