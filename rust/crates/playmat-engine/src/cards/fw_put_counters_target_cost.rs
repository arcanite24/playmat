//! `PutCountersTargetCost`: "put [counter] on a creature you control" (1-arg constructor using
//! `StaticFilters.FILTER_CONTROLLED_CREATURE`). Not a target in MTG rules (`withNotTarget(true)`), so shroud/hexproof
//! do not apply.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("PutCountersTargetCost", can_pay, pay).filters(&["StaticFilters.FILTER_CONTROLLED_CREATURE"]),
];

fn parse_counter(args: &[String]) -> Option<(&'static str, i32)> {
    // Only the 1-arg constructor uses the default FILTER_CONTROLLED_CREATURE filter declared above.
    if args.len() != 1 {
        return None;
    }
    let raw = args[0].trim();
    let rest = raw.strip_prefix("CounterType.")?;
    let (kind, amt_str) = rest.split_once(".createInstance(")?;
    let amt_str = amt_str.strip_suffix(')')?.trim();
    let amount = if amt_str.is_empty() { 1 } else { amt_str.parse::<i32>().ok()? };
    if amount <= 0 {
        return None;
    }
    let name = match kind {
        "M1M1" => "-1/-1",
        "P1P1" => "+1/+1",
        "P2P2" => "+2/+2",
        "P1P0" => "+1/+0",
        "M0M1" => "-0/-1",
        _ => return None,
    };
    Some((name, amount))
}

fn candidates(game: &Game, cx: &PayCostCx, counter_name: &str) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.filter_matches(filter, cx.seat, Some(cx.source), id) && !cant_have_counters(game, id, counter_name)
        })
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let Some((name, _)) = parse_counter(cx.args) else {
        return false;
    };
    !candidates(game, cx, name).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some((name, amount)) = parse_counter(cx.args) else {
        return Some(false);
    };
    let objs = candidates(game, cx, name);
    if objs.is_empty() {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &objs, 1, 1)?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(false);
    }
    let n = counters_to_add(game, target, name, amount, Some(cx.seat), false);
    if n > 0 {
        game.obj_mut(target).add_counters(name, n);
        note(game, EventKind::Counters, Some(cx.seat), None, Some(Target::Obj(target)), n);
        counters_put_triggers(game, target, name, n, Some(cx.seat));
        if log::kept(game) {
            let line = format!(
                "{} puts {} {} counter{} on {}, remaining {}",
                log::player(cx.seat),
                n,
                name,
                if n == 1 { "" } else { "s" },
                log::object(game, target),
                game.obj(target).counter(name)
            );
            log::inform(game, line);
        }
    }
    Some(true)
}
