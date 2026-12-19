//! Cemetery Puca: "Whenever a creature dies, you may pay {1}. If you do, Cemetery Puca becomes a copy of that
//! creature, except it has this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CemeteryPuca.CemeteryPucaEffect", apply)];

/// Copies the dying creature's copiable values (from battlefield or LKI) while keeping Cemetery Puca's triggered
/// ability.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(from) = cx.item.died.map(|(o, _)| o).or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let src = cx.source_id();
    let is_puca = |e: &EffectDef| {
        matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == "CemeteryPuca.CemeteryPucaEffect")
    };
    let mine = |a: &AbilityDef| match a {
        AbilityDef::TriggeredAbility { effects, .. } => effects.iter().any(|e| match e {
            EffectDef::CardEffect { .. } => is_puca(e),
            EffectDef::DoIfCostPaid { effect, also, .. } => {
                effect.as_deref().is_some_and(is_puca) || also.iter().any(is_puca)
            }
            _ => false,
        }),
        _ => false,
    };
    let ability = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned();
    let mut copy = {
        let o = game.obj(from);
        if o.zone == Zone::Battlefield {
            (*o.copiable()).clone()
        } else {
            o.lki_def.as_ref().map(|d| (**d).clone()).unwrap_or_else(|| (*o.copiable()).clone())
        }
    };
    if let Some(ab) = ability {
        copy.abilities.push(ab);
    }
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
