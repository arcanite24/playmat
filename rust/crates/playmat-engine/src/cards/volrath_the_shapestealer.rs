//! Volrath, the Shapestealer: "{1}: Until your next turn, Volrath, the Shapestealer becomes a copy of target creature
//! with a counter on it, except it's 7/5 and it has this ability."

use super::*;
use crate::state::AnimatedUntil;

const EFFECT: &str = "VolrathTheShapestealer.VolrathTheShapestealerEffect";

pub const HANDLERS: &[Handler] = &[Handler::effect("VolrathTheShapestealer.VolrathTheShapestealerEffect", apply)];

/// Until the controller's next turn begins, turns Volrath into a copy of the targeted creature except it is 7/5 and
/// keeps this activated ability.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::SimpleActivatedAbility { effects, .. }
        | AbilityDef::ActivateAsSorceryActivatedAbility { effects, .. } => {
            effects.iter().any(|e| matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == EFFECT))
        }
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else {
        return Some(());
    };
    let target_zcc = game.obj(target).zcc;
    let target_is_animated = game.animated_until_turn_of.iter().any(|a| a.obj == target && a.zcc == target_zcc);
    let base = if target_is_animated { game.obj(target).def.clone() } else { game.obj(target).copiable() };
    let mut copy = (*base).clone();
    copy.abilities.push(ability);
    copy.remove_pt_cda();
    copy.power = 7;
    copy.toughness = 5;

    let ob = game.obj(src);
    let old_def = ob.def.clone();
    let zcc = ob.zcc;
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
    ob.base_pt = None;
    ob.base_pt_at = 0;
    ob.def = Arc::new(copy);
    Some(())
}
