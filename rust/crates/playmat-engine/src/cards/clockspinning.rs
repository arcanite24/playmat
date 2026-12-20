//! Clockspinning: "Buyback {3}. Choose a counter on target permanent or suspended card. Remove that counter
//! from that permanent or card or put another of those counters on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Clockspinning.ClockspinningAddOrRemoveCounterEffect", apply)];

/// Picks one counter type present on `target` (prompting if there are two or more kinds).
fn pick_counter(game: &mut Game, d: &mut dyn Decider, you: Seat, target: ObjId, msg_verb: &str) -> Option<Option<String>> {
    let kinds: Vec<String> = game
        .obj(target)
        .counters
        .iter()
        .filter(|(_, k)| *k > 0)
        .map(|(n, _)| n.clone())
        .collect();
    if kinds.is_empty() {
        return Some(None);
    }
    if kinds.len() == 1 {
        return Some(Some(kinds[0].clone()));
    }
    let name = game.obj(target).name().to_string();
    let q = Query::Choice {
        message: format!("Choose a counter type to {msg_verb} {name}"),
        choices: kinds.clone(),
    };
    loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if kinds.contains(&t) => return Some(Some(t)),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Asks whether to remove a counter or add another of a chosen counter type on the target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let on_bf = game.obj(target).zone == Zone::Battlefield;
    let is_suspended = game.obj(target).zone == Zone::Exile && game.obj(target).suspended;
    if !on_bf && !is_suspended {
        return Some(());
    }
    if choose_use(game, d, you, "Remove a counter?")? {
        let Some(counter) = pick_counter(game, d, you, target, "remove from")? else {
            return Some(());
        };
        let o = game.obj_mut(target);
        o.add_counters(&counter, -1);
        o.counters.retain(|(_, k)| *k > 0);
        if counter == "time" && game.obj(target).counter("time") == 0 {
            time_counter_removed_trigger(game, target);
        }
    } else {
        let Some(counter) = pick_counter(game, d, you, target, "add to")? else {
            return Some(());
        };
        if on_bf {
            put_counters(game, target, &counter, 1, you);
        } else {
            game.obj_mut(target).add_counters(&counter, 1);
        }
    }
    Some(())
}
