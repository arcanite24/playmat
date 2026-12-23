//! Locke, Treasure Hunter:
//! - "Locke can't be blocked by creatures with greater power."
//! - "Mug - Whenever Locke attacks, each player mills a card. If a land card was milled this way, create a Treasure
//!   token. Until end of turn, you may cast a spell from among those cards."

use super::*;
use crate::card::CardDef;
use crate::state::ResolvedStatic;

const CAST_ONE: &str = "LockeTreasureHunter.LockeTreasureHunterCastOneEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("LockeTreasureHunter.LockeTreasureHunterPredicate", greater_power),
    Handler::effect("LockeTreasureHunter.LockeTreasureHunterEffect", apply)
        .tokens(&["TreasureToken"]),
    Handler::as_though(CAST_ONE, AsThough::PlayThen(can_cast, mark_used)),
];

fn greater_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    if game.obj(src).zone != Zone::Battlefield {
        return false;
    }
    game.power_toughness(src).0 < game.power_toughness(id).0
}

fn used_key(cx: &StaticCx) -> String {
    format!("locke_used_{}", cx.timestamp)
}

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || face.is(CardType::Land) {
        return None;
    }
    let key = used_key(cx);
    let already_used = game.watch.card_watch.iter().any(|(k, o, v)| k == &key && *o == cx.source && *v != 0);
    if already_used {
        return None;
    }
    let ok = cx
        .targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc));
    ok.then(PlayWay::default)
}

fn mark_used(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _seat: Seat, _spell: ObjId) -> Option<()> {
    let matching_ts: Vec<u64> = game
        .card_statics
        .iter()
        .filter(|r| {
            r.source == source
                && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == CAST_ONE)
        })
        .map(|r| r.timestamp)
        .collect();
    for ts in matching_ts {
        let key = format!("locke_used_{ts}");
        game.watch.card_watch.push((key, source, 1));
    }
    Some(())
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut milled = Vec::new();
    let mut saw_land = false;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(&card) = game.player(p).library.first() {
            game.move_to(card, Zone::Graveyard);
            if game.obj(card).def.is(CardType::Land) {
                saw_land = true;
            }
            milled.push((Target::Obj(card), game.obj(card).zcc));
        }
    }
    if saw_land {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
        }
    }
    if !milled.is_empty() {
        let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(CAST_ONE)) else {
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
            targets: milled,
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}
