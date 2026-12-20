//! Irma, Part-Time Mutant: "At the beginning of combat on your turn, Irma becomes a copy of up to one other target
//! creature you control, except her name is Irma, Part-Time Mutant and she has this ability. Then put a +1/+1 counter
//! on her."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IrmaPartTimeMutant.IrmaPartTimeMutantEffect", apply)];

/// Copies the targeted creature's copiable values onto Irma, keeping her name "Irma, Part-Time Mutant" and re-adding
/// this beginning-of-combat ability (matching `IrmaPartTimeMutantCopyApplier`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::TriggeredAbility { effects, .. } => effects.iter().any(|e| {
            matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == "IrmaPartTimeMutant.IrmaPartTimeMutantEffect")
        }),
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else { return Some(()) };
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.name = "Irma, Part-Time Mutant".into();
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
