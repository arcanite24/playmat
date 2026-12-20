//! Lazav, the Multifarious: "When Lazav, the Multifarious enters, surveil 1. {X}: Lazav, the Multifarious becomes
//! a copy of target creature card in your graveyard with mana value X, except its name is Lazav, the Multifarious,
//! it's legendary in addition to its other types, and it has this ability."

use super::*;

const EFFECT: &str = "LazavTheMultifarious.LazavTheMultifariousEffect";

pub const HANDLERS: &[Handler] = &[Handler::effect("LazavTheMultifarious.LazavTheMultifariousEffect", apply)];

/// Copies target creature card in your graveyard while keeping the name "Lazav, the Multifarious", the legendary
/// supertype, and this activated ability (`LazavTheMultifariousCopyApplier`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Graveyard {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::SimpleActivatedAbility { effects, .. } => effects.iter().any(|e| {
            matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == EFFECT)
        }),
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else {
        return Some(());
    };
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.name = "Lazav, the Multifarious".into();
    if !copy.supertypes.iter().any(|s| s == "LEGENDARY") {
        copy.supertypes.push("LEGENDARY".into());
    }
    copy.abilities.push(ability);
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
