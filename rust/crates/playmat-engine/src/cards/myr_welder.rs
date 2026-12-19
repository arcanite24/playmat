//! Myr Welder: "Imprint - {T}: Exile target artifact card from a graveyard. Myr Welder has all activated abilities of
//! all cards exiled with it."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MyrWelder.MyrWelderEffect", apply),
    Handler::continuous("MyrWelder.MyrWelderContinuousEffect", itself, Layer::Ability(gives)),
];

/// Exiles the targeted artifact card from a graveyard and links it to this permanent (imprint), only while this
/// permanent is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// All activated and mana abilities that work on the battlefield from every card exiled with this permanent.
fn gives(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Vec::new();
    }
    let zcc = game.obj(cx.source).zcc;
    let mut cards = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == cx.source && z == zcc && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some((cx.source, zcc)) && !cards.contains(&c) {
            cards.push(c);
        }
    }
    let mut out = Vec::new();
    for card in cards {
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
