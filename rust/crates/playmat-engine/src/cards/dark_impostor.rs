//! Dark Impostor: "{4}{B}{B}: Exile target creature and put a +1/+1 counter on Dark Impostor. Dark Impostor has all
//! activated abilities of all creature cards exiled with it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DarkImpostor.DarkImpostorExileTargetEffect", apply),
    Handler::continuous("DarkImpostor.DarkImpostorContinuousEffect", affects, Layer::Ability(gives)),
];

/// Exiles the targeted creature under Dark Impostor's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        game.obj_mut(perm).exiled_with = Some(cx.source);
        game.exiled_for_source.push((cx.source.0, cx.source.1, perm));
    }
    Some(())
}

fn exiled_creatures(game: &Game, src: ObjId) -> Vec<ObjId> {
    let zcc = game.obj(src).zcc;
    let mut out = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src
            && z == zcc
            && game.obj(c).zone == Zone::Exile
            && game.has_type(c, CardType::Creature)
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && !exiled_creatures(game, cx.source).is_empty()
}

fn gives(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for card in exiled_creatures(game, cx.source) {
        for a in &game.obj(card).def.abilities {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            if !elsewhere && (a.activated().is_some() || a.mana().is_some()) {
                out.push(a.clone());
            }
        }
    }
    out
}
