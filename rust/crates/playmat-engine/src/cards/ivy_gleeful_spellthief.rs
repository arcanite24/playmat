//! Ivy, Gleeful Spellthief: "Flying. Whenever a player casts a spell that targets only a single creature other than
//! Ivy, Gleeful Spellthief, you may copy that spell. The copy targets Ivy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IvyGleefulSpellthief.IvyGleefulSpellthiefEffect", apply)];

/// Copies the triggering spell on the stack without asking for new targets, then retargets the copy to Ivy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let ivy = cx.source_id();
    let ivy_zcc = game.obj(ivy).zcc;
    let copy = copy_spell_with(game, d, &original, cx.controller(), false, false)?;
    if let Some(top) = Arc::make_mut(&mut game.stack).iter_mut().rev().find(|i| i.card == copy) {
        top.targets = vec![vec![Target::Obj(ivy)]];
        top.target_zcc = vec![vec![ivy_zcc]];
    }
    Some(())
}
