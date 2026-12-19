//! Aethersnatch: "Gain control of target spell. You may choose new targets for it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Aethersnatch.AethersnatchEffect", apply)];

/// Gains control of the target spell on the stack and lets its new controller choose new targets for it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().position(|s| s.card == spell && s.ability.is_none() && s.delayed.is_none()) else {
        return Some(());
    };
    Arc::make_mut(&mut game.stack)[at].controller = you;
    game.obj_mut(spell).controller = you;
    if log::kept(game) {
        let line = format!("{} got control of {} spell.", log::player(you), game.obj(spell).name());
        log::inform(game, line);
    }
    if !choose_new_targets(game, d, at, you, false) {
        return None;
    }
    Some(())
}
