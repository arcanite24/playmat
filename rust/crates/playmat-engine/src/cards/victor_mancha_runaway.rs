//! Victor Mancha, Runaway: "When Victor Mancha enters, exile target card from your graveyard. You may play it for as
//! long as you control Victor Mancha."

use super::*;
use crate::state::ResolvedStatic;

const PLAY: &str = "VictorManchaRunaway.VictorManchaRunawayPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VictorManchaRunaway.VictorManchaRunawayEffect", apply),
    Handler::as_though(PLAY, AsThough::Play(play)).lasting(),
];

/// Records the exiled targeted card in Victor Mancha's exile zone and installs a lasting play-from-exile permission
/// for as long as the controller controls Victor Mancha.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let Some(Target::Obj(card)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let orig_zcc = cx.item.target_zcc.first().and_then(|zs| zs.first()).copied().unwrap_or(0);
    let exiled_zcc = {
        let o = game.obj(card);
        if o.zone != Zone::Exile || (o.zcc != orig_zcc + 1 && o.zcc != orig_zcc) {
            return Some(());
        }
        o.zcc
    };
    if !game.exiled_for_source.contains(&(src, src_zcc, card)) {
        game.exiled_for_source.push((src, src_zcc, card));
    }
    let ts = game.timestamp();
    let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(PLAY)) else {
        return Some(());
    };
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![src_zcc.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp: ts,
        targets: vec![(Target::Obj(card), exiled_zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Allows playing the exiled card while it remains in Victor Mancha's exile zone and you control Victor Mancha.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile {
        return None;
    }
    if !cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && *zcc == o.zcc) {
        return None;
    }
    let src_zcc: u32 = cx.args.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let src_obj = game.obj(cx.source);
    if src_obj.zone != Zone::Battlefield || src_obj.controller != cx.controller || src_obj.zcc != src_zcc {
        return None;
    }
    if !game.exiled_for_source.contains(&(cx.source, src_zcc, id)) {
        return None;
    }
    Some(PlayWay::default())
}
