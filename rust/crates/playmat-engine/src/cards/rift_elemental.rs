//! Rift Elemental: "{1}{R}, Remove a time counter from a permanent you control or suspended card you own: Rift
//! Elemental gets +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "RiftElemental.RiftElementalCost",
    can_pay,
    pay,
)];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let mut out: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == cx.seat && o.counter("time") > 0
        })
        .collect();
    for &id in game.exile.iter() {
        let o = game.obj(id);
        if o.owner == cx.seat && o.suspended && o.counter("time") > 0 {
            out.push(id);
        }
    }
    out
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !candidates(game, cx).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let objs = candidates(game, cx);
    if objs.is_empty() {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &objs, 1, 1)?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    let o = game.obj(target);
    if o.counter("time") <= 0 {
        return Some(false);
    }
    let was_perm = o.zone == Zone::Battlefield;
    let ob = game.obj_mut(target);
    ob.add_counters("time", -1);
    ob.counters.retain(|(_, n)| *n > 0);
    if was_perm {
        time_counter_removed_trigger(game, target);
    }
    Some(true)
}
