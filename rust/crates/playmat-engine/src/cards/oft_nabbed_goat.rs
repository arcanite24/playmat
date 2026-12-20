//! Oft-Nabbed Goat: "{1}: Draw a card. Gain control of this creature and put a -1/-1 counter on it. Only your
//! opponents may activate this ability and only as a sorcery.
//! When this creature dies, if it had one or more -1/-1 counters on it, its owner draws that many cards and each other
//! player loses that much life."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OftNabbedGoat.OftNabbedGoatGainControlEffect", gain_control),
    Handler::condition("OftNabbedGoat.OftNabbedGoatCondition", had_m1m1_counter),
    Handler::effect("OftNabbedGoat.OftNabbedGoatOwnerDrawsEffect", owner_draws),
];

/// Returns the number of -1/-1 counters on `id` (or that it had when it last left the battlefield).
fn m1m1_count(game: &Game, id: ObjId) -> i32 {
    let o = game.obj(id);
    let counters = if o.zone == Zone::Battlefield { &o.counters } else { &o.lki_counters };
    counters.iter().find(|(k, _)| k == "-1/-1").map_or(0, |(_, v)| *v).max(0)
}

/// Gives the ability's controller indefinite control of this creature while it remains on the battlefield.
fn gain_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let p = game.obj(src);
    let zcc = p.zcc;
    let before = p.controller;
    game.control_changes.push(ControlChange {
        target: src,
        zcc,
        to: you,
        before,
        until: ControlUntil::Forever,
    });
    if before != you {
        set_controller(game, src, you);
    }
    Some(())
}

/// Checks whether the creature had at least one -1/-1 counter on it when it died.
fn had_m1m1_counter(game: &Game, _you: Seat, source: ObjId) -> bool {
    m1m1_count(game, source) >= 1
}

/// Has this creature's owner draw cards equal to its -1/-1 counters and each other player lose that much life.
fn owner_draws(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let owner = game.obj(src).owner;
    if game.player(owner).lost {
        return Some(());
    }
    let count = m1m1_count(game, src);
    if count > 0 {
        draw(game, owner, count as usize);
        for p in 0..game.seats() {
            if p != owner && !game.player(p).lost {
                lose_life_by(game, p, count, Some(src), false);
            }
        }
    }
    Some(())
}
