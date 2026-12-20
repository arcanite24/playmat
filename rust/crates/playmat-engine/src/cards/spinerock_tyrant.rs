//! Spinerock Tyrant: "Whenever you cast an instant or sorcery spell with a single target, you may copy it. If you do,
//! those spells gain wither. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpinerockTyrant.SpinerockTyrantCopyEffect", apply)];

/// Copies the triggering spell on the stack (allowing new targets) and grants wither to both the original spell and
/// the copy while they remain on the stack.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let copy = copy_spell_with(game, d, &original, you, true, false)?;
    grant_wither(game, copy);
    grant_wither(game, spell);
    Some(())
}

/// Grants wither to a spell on the stack, stashing its original `CardDef` in `until_end_of_turn_def` so leaving the
/// stack or cleanup restores it.
fn grant_wither(game: &mut Game, spell: ObjId) {
    let ob = game.obj_mut(spell);
    let old = ob.def.clone();
    let mut def = (*old).clone();
    if !def.abilities.contains(&AbilityDef::WitherAbility) {
        def.abilities.push(AbilityDef::WitherAbility);
    }
    ob.def = Arc::new(def);
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
}
