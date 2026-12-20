//! Nashi, Moon Sage's Scion: "Whenever Nashi, Moon Sage's Scion deals combat damage to a player, exile the top card of
//! each player's library. Until end of turn, you may play one of those cards. If you cast a spell this way, pay life
//! equal to its mana value rather than paying its mana cost."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "NashiMoonSagesScion.NashiMoonSagesScionPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NashiMoonSagesScion.NashiMoonSagesScionEffect", exile_top_each),
    Handler::as_though("NashiMoonSagesScion.NashiMoonSagesScionPlayEffect", AsThough::PlayThen(can_play, cast_one)),
];

/// Exiles the top card of each player's library (in turn order from you) and lets you play one of them until end of
/// turn, paying life equal to its mana value instead of its mana cost if you cast a spell this way.
fn exile_top_each(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(c) = game.player(p).library.first().copied() {
            cards.push(c);
        }
    }
    for c in &cards {
        game.move_to(*c, Zone::Exile);
    }
    let targets: Vec<(Target, u32)> = cards
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile)
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: game.timestamp(),
        targets,
        until_turn_of: None,
        lasting: false,
    };
    game.card_statics.push(r);
    Some(())
}

/// Permits playing one card from this trigger's exiled batch until end of turn; spells cost life equal to their mana
/// value instead of their mana cost.
fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile {
        return None;
    }
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    if !cx.targets.iter().all(|(t, z)| matches!(t, Target::Obj(c) if game.obj(*c).zone == Zone::Exile && game.obj(*c).zcc == *z)) {
        return None;
    }
    if face.is(CardType::Land) {
        Some(PlayWay::default())
    } else {
        Some(PlayWay {
            mana: Some(ManaCost::default()),
            costs: vec![CostDef::PayLifeCost { amount: face.mana_value() as i32 }],
        })
    }
}

/// `NashiMoonSagesScionWatcher`: once one spell from this batch is cast through this effect, none of the remaining
/// cards in that batch can be played with it.
fn cast_one(game: &mut Game, _: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let zcc = game.obj(spell).zcc;
    if let Some(r) = game.card_statics.iter_mut().find(|r| {
        r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
            && r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && (*z == zcc || *z + 1 == zcc))
    }) {
        r.targets.clear();
    }
    Some(())
}
