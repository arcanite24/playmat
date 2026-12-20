//! Guardian of the Ages: "Defender. When a creature attacks you or a planeswalker you control, if Guardian of the Ages
//! has defender, it loses defender and gains trample."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GuardianOfTheAges.GuardianOfTheAgesTriggerAbility",
        "new AttacksAllTriggeredAbility(new GuardianOfTheAgesEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.NONE, true)",
        attacks_if_defender,
    ),
    Handler::effect("GuardianOfTheAges.GuardianOfTheAgesEffect", lose_defender_gain_trample),
];

/// Matches Java's `GuardianOfTheAgesTriggerAbility.checkTrigger` (no intervening-if recheck on resolution).
/// `AttacksAllTriggeredAbility(..., SetTargetPointer.NONE, true)` already filters to opponent's creatures
/// declaring an attack, so identical triggers share empty targets and auto-order like Java.
fn attacks_if_defender(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let self_obj = game.obj(item.card);
    self_obj.zone == Zone::Battlefield
        && !self_obj.phased_out
        && game.has_ability(item.card, &AbilityDef::DefenderAbility)
}

/// Removes defender and grants trample for as long as this permanent remains on the battlefield.
/// Preserves the original `CardDef` in `printed_def` so copiable values and zone-change restoration stay intact.
fn lose_defender_gain_trample(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let ob = game.obj_mut(src);
    let old = ob.def.clone();
    let mut def = (*old).clone();
    // Replace Defender in place so ability indices stay aligned for any already-stacked triggers.
    let mut granted = def.abilities.iter().any(|a| matches!(a, AbilityDef::TrampleAbility));
    for a in &mut def.abilities {
        if matches!(a, AbilityDef::DefenderAbility) && !granted {
            *a = AbilityDef::TrampleAbility;
            granted = true;
        }
    }
    if !granted {
        def.abilities.push(AbilityDef::TrampleAbility);
    }
    ob.def = Arc::new(def);
    if ob.printed_def.is_none() {
        ob.printed_def = Some(old);
    }
    Some(())
}
