//! Magus of the Jar: "{T}, Sacrifice Magus of the Jar: Each player exiles all cards from their hand face down and
//! draws seven cards. At the beginning of the next end step, each player discards their hand and returns to their hand
//! each card they exiled this way."

use super::*;
use crate::state::Delayed;

const DELAYED: &str = "MagusOfTheJar.MagusoftheJarDelayedEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MagusOfTheJar.MagusoftheJarEffect", apply),
    Handler::effect("MagusOfTheJar.MagusoftheJarDelayedEffect", return_exiled),
];

/// Living players in turn order starting from `you`.
fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|k| (you + k) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Exiles each player's hand face down, has each player draw seven cards, and schedules the end-step delayed trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let order = players_in_range(game, you);
    let mut exiled_all: Vec<ObjId> = Vec::new();
    for &p in &order {
        let hand = game.player(p).hand.clone();
        for c in hand {
            game.move_to(c, Zone::Exile);
            exiled_all.push(c);
        }
    }
    for &p in &order {
        dredge_or_draw(game, d, p, 7);
        if d.stopped() {
            return None;
        }
    }
    let mut args: Vec<String> = Vec::new();
    for c in exiled_all {
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).face_down = true;
            game.obj_mut(c).exiled_face_down = true;
            let zcc = game.obj(c).zcc;
            args.push(format!("{}:{zcc}", c.0));
        }
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED, "args": args})).ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, each player discards their hand and returns to their hand each card they exiled this way.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Each player discards their hand and returns to their hand each card they own that was exiled this way.
fn return_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let tracked: Vec<(ObjId, u32)> = cx
        .args
        .iter()
        .filter_map(|s| {
            let (id, zcc) = s.split_once(':')?;
            Some((ObjId(id.parse().ok()?), zcc.parse().ok()?))
        })
        .collect();
    for p in players_in_range(game, cx.controller()) {
        let hand_size = game.player(p).hand.len() as i32;
        if hand_size > 0 {
            discard(game, d, p, hand_size);
            if d.stopped() {
                return None;
            }
        }
        for &(c, zcc) in &tracked {
            let o = game.obj(c);
            if o.zone == Zone::Exile && o.zcc == zcc && !o.token && o.owner == p {
                game.move_to(c, Zone::Hand);
            }
        }
    }
    Some(())
}
