//! Jaya, Fiery Negotiator's emblem: "Whenever you cast a red instant or sorcery spell, copy it twice. You may choose
//! new targets for the copies."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JayaFieryNegotiatorEmblem.JayaFieryNegotiatorEmblemEffect", apply)];

/// `spell.createCopyOnStack(game, source, source.getControllerId(), true, 2)` for the cast spell (`getValue("spellCast")`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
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
