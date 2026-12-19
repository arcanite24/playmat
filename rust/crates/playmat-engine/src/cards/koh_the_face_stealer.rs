//! Koh, the Face Stealer: "When Koh enters, exile up to one other target creature. Whenever another nontoken
//! creature dies, you may exile it. Pay 1 life: Choose a creature card exiled with Koh. Koh has all activated and
//! triggered abilities of the last chosen card."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KohTheFaceStealer.KohTheFaceStealerChooseEffect", choose_card),
    Handler::continuous("KohTheFaceStealer.KohTheFaceStealerAbilityEffect", itself, Layer::Ability(gives)),
];

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Chooses a creature card exiled with Koh and records it as the last chosen card (`Obj::chosen`).
fn choose_card(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let mut candidates: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| {
            *s == src && *z == src_zcc && game.obj(*c).zone == Zone::Exile && game.has_type(*c, CardType::Creature)
        })
        .map(|(_, _, c)| *c)
        .collect();
    candidates.dedup();
    if candidates.is_empty() {
        return Some(());
    }
    let q = Query::Cards { objs: candidates.clone(), required: true };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if candidates.contains(&o) => break o,
            Answer::Obj(_) => {}
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let chosen_zcc = game.obj(chosen).zcc;
    game.obj_mut(src).chosen = Some((chosen, chosen_zcc));
    Some(())
}

/// Grants Koh all activated and triggered abilities of the last chosen card still exiled with this instance of Koh.
fn gives(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let Some((card, card_zcc)) = game.obj(cx.source).chosen else { return Vec::new() };
    let src_zcc = game.obj(cx.source).zcc;
    if game.obj(card).zone != Zone::Exile || game.obj(card).zcc != card_zcc {
        return Vec::new();
    }
    if !game.exiled_for_source.iter().any(|(s, z, c)| *s == cx.source && *z == src_zcc && *c == card) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for a in &game.obj(card).def.abilities {
        let elsewhere = matches!(
            a,
            AbilityDef::CyclingAbility { .. }
                | AbilityDef::ChannelAbility { .. }
                | AbilityDef::NinjutsuAbility { .. }
                | AbilityDef::ForecastAbility { .. }
                | AbilityDef::TurnFaceUpAbility { .. }
                | AbilityDef::GraveyardActivatedAbility { .. }
        );
        if !elsewhere && (a.activated().is_some() || a.mana().is_some() || a.triggered().is_some()) && !out.contains(a)
        {
            out.push(a.clone());
        }
    }
    out
}
