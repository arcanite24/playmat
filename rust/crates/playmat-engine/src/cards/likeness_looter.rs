//! Likeness Looter: "{X}: Likeness Looter becomes a copy of target creature card in your graveyard with mana value X,
//! except it has flying and this ability. Activate only as a sorcery."

use super::*;

const EFFECT: &str = "LikenessLooter.LikenessLooterEffect";

pub const HANDLERS: &[Handler] = &[Handler::effect("LikenessLooter.LikenessLooterEffect", apply)];

/// `game.addEffect(new CopyEffect(Duration.Custom, newBluePrint, permanent.getId()), source)` with flying and this
/// activated ability added to the copy's blueprint.
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Graveyard {
        return Some(());
    }
    let src = cx.source_id();
    let mine = |a: &AbilityDef| match a {
        AbilityDef::ActivateAsSorceryActivatedAbility { effects, .. }
        | AbilityDef::SimpleActivatedAbility { effects, .. } => effects.iter().any(|e| {
            matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == EFFECT)
        }),
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else { return Some(()) };
    let mut copy = (*game.obj(of).copiable()).clone();
    if !copy.abilities.contains(&AbilityDef::FlyingAbility) {
        copy.abilities.push(AbilityDef::FlyingAbility);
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
