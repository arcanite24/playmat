//! Mizzix, Replica Rider: "Whenever you cast a spell from anywhere other than your hand, you may pay {1}{U/R}. If you
//! do, copy that spell and you may choose new targets for the copy. If the copy is a permanent spell, it gains haste
//! and 'At the beginning of your end step, sacrifice this permanent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MizzixReplicaRider.MizzixReplicaRiderEffect", apply)];

/// Copies the spell cast from a zone other than hand, allowing new targets. If the copy is a permanent spell, it
/// gains haste and the beginning-of-end-step sacrifice trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let original = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned()
        .unwrap_or_else(|| StackItem::spell(spell, you));
    let copy = copy_spell_with(game, d, &original, you, true, false)?;
    let is_perm = game.obj(copy).def.types.iter().any(|t| {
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
    if is_perm {
        let sac_trigger: AbilityDef = serde_json::from_value(serde_json::json!({
            "class": "TriggeredAbility",
            "on": {"e": "step_begins", "step": "end", "who": "you"},
            "effects": [{"class": "SacrificeSourceEffect"}],
            "rule": "At the beginning of your end step, sacrifice this permanent."
        }))
        .ok()?;
        let def = Arc::make_mut(&mut game.obj_mut(copy).def);
        if !def.abilities.contains(&AbilityDef::HasteAbility) {
            def.abilities.push(AbilityDef::HasteAbility);
        }
        def.abilities.push(sac_trigger);
    }
    Some(())
}
