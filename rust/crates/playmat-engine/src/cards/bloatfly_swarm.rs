//! Bloatfly Swarm: "Flying. Bloatfly Swarm enters the battlefield with five +1/+1 counters on it. If damage would be
//! dealt to Bloatfly Swarm while it has a +1/+1 counter on it, prevent that damage, remove that many +1/+1 counters
//! from it, then give each player a rad counter for each +1/+1 counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BloatflySwarm.BloatflySwarmPreventionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.preventable
        && ev.target == Some(cx.source)
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(cx.source).counter("+1/+1") > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount;
    if amount <= 0 {
        return false;
    }
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented <= 0 {
        return false;
    }
    let have = game.obj(cx.source).counter("+1/+1");
    let removed = prevented.min(have);
    if removed > 0 {
        game.obj_mut(cx.source).add_counters("+1/+1", -removed);
        for p in 0..game.seats() {
            if game.player(p).lost {
                continue;
            }
            let counters = &mut game.player_mut(p).counters;
            match counters.iter_mut().find(|(n, _)| n == "rad") {
                Some((_, k)) => *k += removed,
                None => counters.push(("rad".to_string(), removed)),
            }
        }
    }
    ev.amount == 0
}
