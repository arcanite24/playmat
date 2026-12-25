//! Primeval Spawn: "If Primeval Spawn would enter the battlefield and it wasn't cast or no mana was spent to cast it,
//! exile it instead. Vigilance, trample, lifelink. When Primeval Spawn leaves the battlefield, exile the top ten cards
//! of your library. You may cast any number of spells with total mana value 10 or less from among them without paying
//! their mana costs."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const CAST_FREE: &str = "PrimevalSpawn.CastFromTopTenFree";

pub const HANDLERS: &[Handler] = &[
    Handler::replacement_d(
        "PrimevalSpawn.PrimevalSpawnReplacementEffect",
        &[EventType::EntersBattlefield],
        applies_exile,
        replace_exile,
    )
    .in_any_zone(),
    Handler::effect("PrimevalSpawn.PrimevalSpawnSpellEffect", exile_top_ten),
    Handler::as_though(CAST_FREE, AsThough::PlayThen(can_cast_free, mark_cast_mv)),
];

fn applies_exile(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.target != Some(cx.source) {
        return false;
    }
    let o = game.obj(cx.source);
    !o.cast || o.mana_spent == 0
}

fn replace_exile(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    game.move_to(cx.source, Zone::Exile);
    Some(true)
}

fn exile_top_ten(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let top: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
    let mut targets = Vec::new();
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let zcc = game.obj(card).zcc;
            targets.push((Target::Obj(card), zcc));
        }
    }
    if targets.is_empty() {
        return Some(());
    }
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST_FREE})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: eff,
        source: src,
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    let _ = src_zcc;
    Some(())
}

fn mv_key(src_zcc: u32) -> String {
    format!("primeval_spawn_mv:{src_zcc}")
}

fn can_cast_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || face.is(CardType::Land) {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc) {
        return None;
    }
    let used = game.get_turn_watch(&mv_key(game.obj(cx.source).zcc), cx.source);
    if used + face.mana_value() as i32 > 10 {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn mark_cast_mv(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, card: ObjId) -> Option<()> {
    let mv = game.obj(card).def.mana_value() as i32;
    let key = mv_key(game.obj(source).zcc);
    game.inc_turn_watch(&key, source, mv);
    Some(())
}
