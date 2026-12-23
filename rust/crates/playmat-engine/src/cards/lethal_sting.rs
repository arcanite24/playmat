//! Lethal Sting: "As an additional cost to cast Lethal Sting, put a -1/-1 counter on a creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("LethalSting.LethalStingCost", can_pay, pay).filters(&["StaticFilters.FILTER_CONTROLLED_CREATURE"]),
];

/// Candidates that can receive a -1/-1 counter (not a target in MTG rules).
fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.filter_matches(filter, cx.seat, Some(cx.source), id) && !cant_have_counters(game, id, "-1/-1")
        })
        .collect()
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
    if game.obj(target).zone != Zone::Battlefield {
        return Some(false);
    }
    let n = counters_to_add(game, target, "-1/-1", 1, Some(cx.seat), false);
    if n > 0 {
        game.obj_mut(target).add_counters("-1/-1", n);
        note(game, EventKind::Counters, Some(cx.seat), None, Some(Target::Obj(target)), n);
        counters_put_triggers(game, target, "-1/-1", n, Some(cx.seat));
        if log::kept(game) {
            let line = format!(
                "{} puts {} -1/-1 counter{} on {}, remaining {}",
                log::player(cx.seat),
                n,
                if n == 1 { "" } else { "s" },
                log::object(game, target),
                game.obj(target).counter("-1/-1")
            );
            log::inform(game, line);
        }
    }
    Some(true)
}
