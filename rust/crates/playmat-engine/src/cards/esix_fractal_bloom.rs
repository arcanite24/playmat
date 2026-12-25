//! Esix, Fractal Bloom: "Flying. The first time you would create one or more tokens during each of your turns, you
//! may instead choose a creature other than Esix, Fractal Bloom and create that many tokens that are copies of that
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "EsixFractalBloom.EsixFractalBloomEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield
        || ev.player != cx.controller
        || game.active != Some(cx.controller)
        || ev.amount <= 0
    {
        return false;
    }
    let already_created = game
        .watch
        .entered_permanents
        .iter()
        .any(|&(id, _, controller)| controller == cx.controller && game.obj(id).token);
    if already_created {
        return false;
    }
    game.battlefield.iter().any(|&id| {
        id != cx.source && game.has_type(id, CardType::Creature)
    })
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let src = cx.source;
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.has_type(id, CardType::Creature))
        .collect();
    if candidates.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        0,
        1,
        "a creature to copy instead of creating tokens",
    )?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    let n = ev.amount.max(0) as u32;
    if n == 0 {
        return Some(false);
    }
    let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CreateTokenCopyTargetEffect",
        "number": n
    })) else {
        return Some(false);
    };
    let item = StackItem::spell(src, you);
    let src_zcc = game.obj(src).zcc;
    apply_each_effect(
        game,
        d,
        &item,
        &[eff],
        &[vec![Target::Obj(target)]],
        (src, src_zcc),
    );
    if d.stopped() {
        return None;
    }
    Some(true)
}
