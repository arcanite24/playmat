//! Echo Mage: "LEVEL 4+ 2/5: {U}{U}, {T}: Copy target instant or sorcery spell twice. You may choose new targets for
//! the copies."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoMage.EchoMageEffect", apply)];

/// Copies the targeted instant or sorcery spell on the stack twice, allowing new targets for each copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    for _ in 0..2 {
        copy_spell_with(game, d, &original, you, true, false)?;
    }
    Some(())
}
