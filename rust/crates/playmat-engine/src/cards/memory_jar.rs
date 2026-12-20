//! Memory Jar: "{T}, Sacrifice Memory Jar: Each player exiles all cards from their hand face down and draws seven
//! cards. At the beginning of the next end step, each player discards their hand and returns to their hand each card
//! they exiled this way."

use super::*;
use crate::state::Delayed;

const DELAYED_EFFECT: &str = "MemoryJar.MemoryJarDelayedEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MemoryJar.MemoryJarEffect", apply),
    Handler::effect(DELAYED_EFFECT, delayed_apply),
];

/// Exiles each player's hand face down, has each player draw seven cards, and schedules returning the exiled cards
/// after each player discards their hand at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).collect();
    let mut exiled: Vec<ObjId> = Vec::new();
    for &p in &order {
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        for c in hand {
            game.move_to(c, Zone::Exile);
            exiled.push(c);
        }
    }
    for &p in &order {
        if game.player(p).lost {
            continue;
        }
        dredge_or_draw(game, d, p, 7);
        if d.stopped() {
            return None;
        }
    }
    let mut fixed: Vec<(ObjId, u32)> = Vec::new();
    for c in exiled {
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.obj_mut(c).exiled_face_down = true;
            fixed.push((c, game.obj(c).zcc));
        }
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED_EFFECT})).ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, each player discards their hand and returns to their hand each card they exiled this way.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// At the beginning of the next end step, each player discards their hand and returns to their hand each card they
/// exiled with Memory Jar.
fn delayed_apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let cards = cx.objs(0);
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand_len = game.player(p).hand.len() as i32;
        if hand_len > 0 {
            discard(game, d, p, hand_len);
            if d.stopped() {
                return None;
            }
        }
        for &c in &cards {
            if game.obj(c).zone == Zone::Exile && !game.obj(c).token && game.obj(c).owner == p {
                game.obj_mut(c).exiled_face_down = false;
                game.obj_mut(c).face_down = false;
                game.move_to(c, Zone::Hand);
            }
        }
    }
    Some(())
}
