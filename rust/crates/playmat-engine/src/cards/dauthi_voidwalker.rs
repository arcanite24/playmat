//! Dauthi Voidwalker:
//! - "If a card would be put into an opponent's graveyard from anywhere, instead exile it with a void counter on it."
//! - "{T}, Sacrifice Dauthi Voidwalker: Choose an exiled card an opponent owns with a void counter on it. You may play
//!   it this turn without paying its mana cost."

use super::*;
use crate::card::{CardDef, ManaCost};
use crate::state::ResolvedStatic;

const PLAY_FREE: &str = "DauthiVoidwalker.DauthiVoidwalkerPlayFreeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "DauthiVoidwalker.DauthiVoidwalkerReplacementEffect",
        &[EventType::ZoneChange],
        rep_applies,
        rep_replace,
    ),
    Handler::effect("DauthiVoidwalker.DauthiVoidwalkerPlayEffect", play_effect),
    Handler::as_though(PLAY_FREE, AsThough::Play(play_free)),
];

fn rep_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else {
        return false;
    };
    let o = game.obj(id);
    !o.token && o.owner != cx.controller
}

fn rep_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    if let Some(id) = ev.target {
        if !game.obj(id).token {
            let zcc = game.obj(cx.source).zcc;
            if !game.exiled_for_source.iter().any(|&(s, z, c)| s == cx.source && z == zcc && c == id) {
                game.exiled_for_source.push((cx.source, zcc, id));
            }
        }
    }
    false
}

fn play_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let matches = cx
        .targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc));
    matches.then(|| PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn play_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exile = game.exile.to_vec();
    let candidates: Vec<ObjId> = exile
        .into_iter()
        .filter(|&id| {
            let o = game.obj(id);
            let void_exiled = o.counter("void") >= 1
                || game
                    .exiled_for_source
                    .iter()
                    .any(|&(s, _, c)| c == id && (s == cx.source_id() || game.obj(s).def.name == "Dauthi Voidwalker"));
            o.owner != you && void_exiled
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &candidates,
        &candidates,
        0,
        1,
        "exiled card an opponent owns with a void counter on it",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let card_zcc = game.obj(card).zcc;
    let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(PLAY_FREE)) else {
        return Some(());
    };
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets: vec![(Target::Obj(card), card_zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}
