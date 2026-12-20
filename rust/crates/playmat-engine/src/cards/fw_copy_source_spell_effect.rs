//! CopySourceSpellEffect: copies the source spell on the stack `amount` times (defaults to 1), letting the controller
//! choose new targets for each copy.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CopySourceSpellEffect", apply).args(&["int"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.arg_int(0).unwrap_or(1);
    if amount <= 0 {
        return Some(());
    }
    let (spell, zcc) = cx.source;
    let on_stack =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned();
    let original = match on_stack {
        Some(o) if game.obj(spell).zcc == zcc => o,
        Some(_) => return Some(()),
        // Mirror rules.rs getSpellOrLKIStack fallback for a targetless reflexive/delayed trigger whose spell left.
        None if cx.item.delayed.is_some()
            && game.obj(spell).zone != Zone::Stack
            && game.obj(spell).def.spell.targets.is_empty() =>
        {
            StackItem::spell(spell, cx.controller())
        }
        None => return Some(()),
    };
    for _ in 0..amount {
        copy_spell_with(game, d, &original, cx.controller(), true, false)?;
    }
    Some(())
}
