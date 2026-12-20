//! Spider-Verse: "The 'legend rule' doesn't apply to Spiders you control. Whenever you cast a spell from anywhere
//! other than your hand, you may copy it. If you do, you may choose new targets for the copy. If the copy is a
//! permanent spell, it gains haste. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpiderVerse.SpiderVerseEffect", apply)];

/// Copies the triggering spell on the stack, allowing new targets. If the copy is a permanent spell, it gains haste
/// (`SpiderVerseCopyApplier`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let copy = copy_spell_with(game, d, &original, you, true, false)?;
    if game.obj(copy).def.is_permanent_card() {
        let def = Arc::make_mut(&mut game.obj_mut(copy).def);
        if !def.abilities.iter().any(|a| matches!(a, AbilityDef::HasteAbility)) {
            def.abilities.push(AbilityDef::HasteAbility);
        }
    }
    Some(())
}
