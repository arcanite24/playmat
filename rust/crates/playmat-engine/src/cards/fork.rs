//! Fork: "Copy target instant or sorcery spell, except that the copy is red. You may choose new targets for the
//! copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Fork.ForkEffect", apply)];

/// Copies the targeted instant or sorcery spell on the stack, sets the copy's color to red, and offers new targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(original) = game.stack.iter().rev().find(|i| i.card == spell).cloned() else {
        return Some(());
    };
    let copy = copy_spell_with(game, d, &original, cx.controller(), true, false)?;
    let zcc = game.obj(copy).zcc;
    Arc::make_mut(&mut game.obj_mut(copy).def).colors = vec![Color::R];
    game.color_overrides.push((copy, zcc, vec![Color::R], false, false));
    Some(())
}
