//! Hakim, Loreweaver: "Flying. {U}{U}: Return target Aura card from your graveyard to the battlefield attached to
//! Hakim. Activate only during your upkeep and only if Hakim isn't enchanted. {U}{U}, {T}: Destroy all Auras attached
//! to Hakim."

use super::*;
use crate::card::{PutCards, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HakimLoreweaver.HakimLoreweaverEffect", apply),
    Handler::condition("HakimLoreweaver.HakimLoreweaverCondition", upkeep_and_unenchanted),
    Handler::effect("HakimLoreweaver.HakimLoreweaverDestroyEffect", destroy_auras),
];

/// Returns the targeted Aura card from your graveyard to the battlefield attached to Hakim if it can legally attach.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(aura) = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard) else {
        return Some(());
    };
    if game.protected_from(src, aura) {
        return Some(());
    }
    let can_attach = match game.obj(aura).def.spell.targets.first() {
        Some(TargetDef::TargetPermanent { filter, .. }) => game.filter_matches(filter, you, Some(aura), src),
        _ => false,
    };
    if !can_attach {
        return Some(());
    }
    game.attach_entering = Some((aura, src, src_zcc));
    let ok = put_cards(game, d, you, &[aura], PutCards::Battlefield);
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    if !ok {
        return None;
    }
    Some(())
}

/// During your upkeep and only if Hakim isn't enchanted by an Aura.
fn upkeep_and_unenchanted(game: &Game, you: Seat, source: ObjId) -> bool {
    if game.step != Some(Step::Upkeep) || game.active != Some(you) {
        return false;
    }
    if game.obj(source).zone != Zone::Battlefield {
        return false;
    }
    !game.battlefield.iter().any(|&a| game.attached(a) == Some(source) && game.has_subtype(a, "Aura"))
}

/// Destroys all Auras attached to Hakim.
fn destroy_auras(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let auras: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&a| game.attached(a) == Some(src) && game.has_subtype(a, "Aura"))
        .collect();
    for aura in auras {
        if game.obj(aura).zone == Zone::Battlefield {
            destroy(game, aura);
        }
    }
    Some(())
}
