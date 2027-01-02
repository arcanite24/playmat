//! Resourceful Defense: "{4}{W}: Move any number of counters from target permanent you control to another target
//! permanent you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ResourcefulDefense.ResourcefulDefenseMoveCounterEffect", apply)];

/// Prompts for how many of each counter kind to move from the first target permanent to the second target permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(from_id) = cx.obj(0) else { return Some(()) };
    let Some(to_id) = cx.obj(1) else { return Some(()) };
    if game.obj(from_id).zone != Zone::Battlefield || game.obj(to_id).zone != Zone::Battlefield {
        return Some(());
    }
    let mut counters: Vec<(String, i32)> =
        game.obj(from_id).counters.iter().filter(|(_, n)| *n > 0).cloned().collect();
    counters.sort_by(|a, b| a.0.cmp(&b.0));
    let defaults = vec![0; counters.len()];
    let ranges: Vec<(i32, i32)> = counters.iter().map(|(_, n)| (0, *n)).collect();
    let total_max: i32 = counters.iter().map(|(_, n)| *n).sum();
    let labels: Vec<String> = counters.iter().map(|(k, _)| k.clone()).collect();
    let choices = multi_amount_labeled(
        game,
        d,
        you,
        defaults,
        ranges,
        (0, total_max),
        labels,
        "Choose counters",
        "Move counters",
    )?;
    for (i, amount) in choices.into_iter().enumerate() {
        if amount > 0 {
            let name = counters[i].0.clone();
            add_counters_by(game, to_id, &name, amount, Some(you));
            if let Some((_, count)) = game.obj_mut(from_id).counters.iter_mut().find(|(k, _)| k == &name) {
                *count -= amount;
            }
            game.obj_mut(from_id).counters.retain(|(_, n)| *n > 0);
        }
    }
    Some(())
}
