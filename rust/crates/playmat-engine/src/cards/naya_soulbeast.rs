//! Naya Soulbeast: "Trample. When you cast this spell, each player reveals the top card of their library. This
//! creature enters with X +1/+1 counters on it, where X is the total mana value of all cards revealed this way."

use super::*;
use crate::state::ResolvedStatic;

const REPL_HANDLER: &str = "NayaSoulbeast.NayaSoulbeastReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NayaSoulbeast.NayaSoulbeastCastEffect", apply),
    Handler::replacement(
        "NayaSoulbeast.NayaSoulbeastReplacementEffect",
        &[EventType::EntersBattlefield],
        applies,
        replace,
    )
    .lasting(),
];

/// Reveals the top card of each living player's library, totals their mana values, and attaches a lasting
/// single-use ETB replacement effect carrying `total + 1` in `game.static_amounts` (0 means already consumed).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let mut cmc = 0i32;
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(&card) = game.player(p).library.first() {
            cmc += game.obj(card).def.mana_value() as i32;
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: src_zcc,
                paren: true,
                cards: vec![(card, Zone::Library)],
            });
        }
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(REPL_HANDLER)).ok()?;
    let ts = game.timestamp();
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp: ts,
        targets: vec![(Target::Obj(src), src_zcc)],
        until_turn_of: None,
        lasting: true,
    };
    game.card_statics.push(r);
    game.static_amounts.push((src, ts, cmc + 1));
    Some(())
}

/// Applies when this object enters the battlefield and the stored counter amount has not been consumed yet.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && cx.left(game, 0) > 0
}

/// Adds the stored number of +1/+1 counters to Naya Soulbeast as it enters and marks the replacement consumed.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let stored = cx.left(game, 0);
    if stored > 0 {
        let amount = stored - 1;
        if amount > 0 {
            if let Some(id) = ev.target {
                add_counters_by(game, id, "+1/+1", amount, Some(cx.controller));
            }
        }
        cx.set_left(game, 0);
    }
    false
}
