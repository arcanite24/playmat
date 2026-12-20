//! Cryptoplasm: "At the beginning of your upkeep, you may have Cryptoplasm become a copy of another target creature,
//! except it has this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cryptoplasm.CryptoplasmEffect", apply)];

/// Makes Cryptoplasm become a copy of another target creature while keeping its own upkeep copy ability.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let original = game.obj(src).printed_def.clone().unwrap_or_else(|| game.obj(src).def.clone());
    let mut copy = (*game.obj(of).copiable()).clone();
    for ab in &original.abilities {
        let mut ab = ab.clone();
        if let AbilityDef::TriggeredAbility { targets, .. } = &mut ab {
            for t in targets {
                if let TargetDef::TargetPermanent { filter, .. } = t {
                    filter.0.retain(|p| !matches!(p, Pred::Another));
                }
            }
        }
        copy.abilities.push(ab);
    }
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(original);
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
