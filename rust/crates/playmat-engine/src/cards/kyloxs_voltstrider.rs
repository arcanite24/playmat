//! Kylox's Voltstrider:
//! - "Collect evidence 6: Kylox's Voltstrider becomes an artifact creature until end of turn."
//! - "Whenever Kylox's Voltstrider attacks, you may cast an instant or sorcery spell from among cards exiled with it.
//!   If that spell would be put into a graveyard, put it on the bottom of its owner's library instead."
//! - "Crew 2"

use super::*;
use crate::state::ResolvedStatic;

const BOTTOM_REPLACE: &str = "KyloxsVoltstrider.KyloxsVoltstriderReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KyloxsVoltstrider.KyloxsVoltstriderEffect", apply),
    Handler::replacement(BOTTOM_REPLACE, &[EventType::ZoneChange], applies_bottom, replace_bottom).lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut candidates: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, c)| {
            let o = game.obj(c);
            if s == src
                && z == zcc
                && o.zone == Zone::Exile
                && (o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery))
            {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    for &c in game.exile.iter() {
        let o = game.obj(c);
        if o.exiled_with == Some((src, zcc))
            && (o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery))
            && !candidates.contains(&c)
        {
            candidates.push(c);
        }
    }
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
        "an instant or sorcery card exiled with Kylox's Voltstrider to cast",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let prev_any_time = game.any_time.replace(true);
    let cast_ok = cast(game, d, you, card);
    game.any_time.set(prev_any_time);
    if d.stopped() {
        return None;
    }
    if cast_ok && game.obj(card).zone == Zone::Stack {
        let stack_zcc = game.obj(card).zcc;
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(BOTTOM_REPLACE)) {
            let effect = EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: src,
                controller: you,
                timestamp,
                targets: vec![(Target::Obj(card), stack_zcc)],
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    Some(())
}

fn applies_bottom(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else {
        return false;
    };
    cx.target_obj(game, 0) == Some(id)
}

fn replace_bottom(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    ev.to = ev.from;
    to_library(game, id, false);
    true
}
