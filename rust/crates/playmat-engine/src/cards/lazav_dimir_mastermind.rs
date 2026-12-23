//! Lazav, Dimir Mastermind: "Hexproof. Whenever a creature card is put into an opponent's graveyard from anywhere,
//! you may have Lazav, Dimir Mastermind become a copy of that card, except its name is Lazav, Dimir Mastermind,
//! it's legendary in addition to its other types, and it has hexproof and this ability."

use super::*;

const EFFECT: &str = "LazavDimirMastermind.LazavDimirMastermindEffect";

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LazavDimirMastermind.LazavDimirMastermindEffect", apply)];

/// `game.addEffect(new CopyEffect(Duration.Custom, newBluePrint, lazav.getId()), source)` with Lazav's name,
/// legendary supertype, hexproof, and this triggered ability added to the copy's blueprint.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::TriggeredAbility { effects, .. } => {
            effects.iter().any(|e| matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == EFFECT))
        }
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else {
        return Some(());
    };
    let mut copy = (*game.obj(of).copiable()).clone();
    copy.name = "Lazav, Dimir Mastermind".into();
    if !copy.supertypes.iter().any(|s| s == "LEGENDARY") {
        copy.supertypes.push("LEGENDARY".into());
    }
    if !copy.abilities.contains(&AbilityDef::HexproofAbility) {
        copy.abilities.push(AbilityDef::HexproofAbility);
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
