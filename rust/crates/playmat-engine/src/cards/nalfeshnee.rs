//! Nalfeshnee: "Whenever you cast a spell from exile, copy it. You may choose new targets for the copy. If it's a
//! permanent spell, the copy gains haste and 'At the beginning of the end step, sacrifice this permanent.'"

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("Nalfeshnee.NalfeshneeEffect", apply).effects(&[
    r#"new GainAbilityTargetEffect(new BeginningOfEndStepTriggeredAbility(TargetController.ANY, new SacrificeSourceEffect(), false), Duration.Custom)"#,
])];

/// Copies the spell cast from exile onto the stack; if it is a permanent spell, adds haste and the end-step
/// sacrifice trigger to the copied spell's definition.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell = cx
        .item
        .cast_spell
        .or_else(|| cx.item.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(spell) = spell else { return Some(()) };
    let original = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned();
    let Some(original) = original else { return Some(()) };
    let copy = copy_spell_with(game, d, &original, you, true, false)?;
    let is_permanent = game.obj(copy).def.types.iter().any(|t| {
        matches!(
            t,
            CardType::Artifact
                | CardType::Battle
                | CardType::Creature
                | CardType::Enchantment
                | CardType::Land
                | CardType::Planeswalker
        )
    });
    if is_permanent {
        let mut def = (*game.obj(copy).def).clone();
        def.abilities.push(AbilityDef::HasteAbility);
        if let Some(EffectDef::GainAbilityTargetEffect { ability, .. }) = cx.effects.first() {
            def.abilities.push((**ability).clone());
        }
        game.obj_mut(copy).def = Arc::new(def);
    }
    Some(())
}
