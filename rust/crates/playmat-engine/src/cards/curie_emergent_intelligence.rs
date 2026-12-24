//! Curie, Emergent Intelligence: "Whenever this creature deals combat damage to a player, draw cards equal to its
//! base power."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("CurieEmergentIntelligence.CurieEmergentIntelligenceValue.NON_NEGATIVE", base_power),
    Handler::effect("CurieEmergentIntelligence.CurieEmergentIntelligenceCopyEffect", copy_creature),
];

fn base_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.obj(source).def.power.max(0)
}

fn copy_creature(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(copy_from) = cx.item.cost_exiled.first().copied() else { return Some(()) };
    let source = cx.source_id();
    let original = game.obj(source).printed_def.clone().unwrap_or_else(|| game.obj(source).def.clone());
    let Some(draw_trigger) =
        original.abilities.iter().find(|ability| matches!(ability, AbilityDef::TriggeredAbility { .. })).cloned()
    else {
        return Some(());
    };
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    copy.abilities.push(draw_trigger);
    let copy = Arc::new(copy);
    let object = game.obj_mut(source);
    if object.printed_def.is_none() {
        object.printed_def = Some(object.def.clone());
    }
    object.copied_def = Some(copy.clone());
    object.def = copy;
    Some(())
}
