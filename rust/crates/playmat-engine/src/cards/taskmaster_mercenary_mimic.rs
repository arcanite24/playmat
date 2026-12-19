//! Taskmaster, Mercenary Mimic: "Photographic Reflexes - At the beginning of your first main phase, until your next
//! turn, Taskmaster becomes a copy of up to one target creature on the battlefield or creature card in a graveyard,
//! except his name is Taskmaster, Mercenary Mimic and he's a legendary Human Mercenary Villain creature."

use super::*;
use crate::state::AnimatedUntil;

pub const HANDLERS: &[Handler] = &[Handler::effect("TaskmasterMercenaryMimic.TaskmasterMercenaryMimicCopyEffect", apply)];

/// Until the controller's next turn begins, turns Taskmaster into a copy of the targeted creature or creature card in
/// a graveyard with name "Taskmaster, Mercenary Mimic" and types legendary Human Mercenary Villain creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    let zone = game.obj(target).zone;
    let base_def = if zone == Zone::Battlefield {
        game.obj(target).copiable()
    } else if zone == Zone::Graveyard {
        game.obj(target).def.clone()
    } else {
        return Some(());
    };
    let mut copy = (*base_def).clone();
    copy.name = "Taskmaster, Mercenary Mimic".into();
    copy.types = vec![CardType::Creature];
    if !copy.supertypes.iter().any(|s| s == "LEGENDARY") {
        copy.supertypes.push("LEGENDARY".into());
    }
    copy.subtypes = vec!["Human".into(), "Mercenary".into(), "Villain".into()];

    let src = cx.source_id();
    let old_def = game.obj(src).def.clone();
    let zcc = game.obj(src).zcc;
    let ob = game.obj(src);
    game.animated_until_turn_of.push(AnimatedUntil {
        obj: src,
        zcc,
        until_turn_of: cx.controller(),
        def: old_def.clone(),
        printed_def: ob.printed_def.clone(),
        base_pt: ob.base_pt,
        base_pt_at: ob.base_pt_at,
    });
    let ob = game.obj_mut(src);
    if ob.printed_def.is_none() {
        ob.printed_def = Some(old_def);
    }
    ob.def = Arc::new(copy);
    Some(())
}
