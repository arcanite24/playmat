//! Cloudstone Curio: "Whenever a nonartifact permanent you control enters, you may return another permanent you
//! control that shares a card type with it to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CloudstoneCurio.CloudstoneCurioEffect", apply)];

/// Lets the controller choose another permanent they control that shares a permanent type with the triggering
/// permanent (or its last known types) and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(Target::Obj(trig)) = cx.obj(0).map(Target::Obj).or_else(|| cx.item.targets.first()?.first().copied())
    else {
        return Some(());
    };
    let zcc = cx.item.target_zcc.first().and_then(|zs| zs.first()).copied();
    let trig_obj = game.obj(trig);
    let types: Vec<CardType> = if trig_obj.zone == Zone::Battlefield && zcc.is_none_or(|z| z == trig_obj.zcc) {
        card_types(game, trig).unwrap_or_else(|| trig_obj.def.types.clone())
    } else {
        trig_obj.lki_def.as_ref().unwrap_or(&trig_obj.def).types.clone()
    }
    .into_iter()
    .filter(|t| {
        matches!(
            t,
            CardType::Artifact
                | CardType::Battle
                | CardType::Creature
                | CardType::Enchantment
                | CardType::Land
                | CardType::Planeswalker
        )
    })
    .collect();
    if types.is_empty() {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| *p != trig && game.obj(*p).controller == you && types.iter().any(|t| game.has_type(*p, *t)))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let q = Query::Target { players: Vec::new(), objs: candidates.clone(), required: false };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if candidates.contains(&o) => break Some(o),
            Answer::Bool(false) => break None,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if let Some(o) = chosen {
        game.move_to(o, Zone::Hand);
    }
    Some(())
}
