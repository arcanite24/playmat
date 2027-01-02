//! Goldberry, River-Daughter:
//! - "{T}: Move a counter of each kind not on Goldberry, River-Daughter from another target permanent you control onto
//!   Goldberry."
//! - "{U}, {T}: Move one or more counters from Goldberry onto another target permanent you control. If you do, draw a
//!   card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GoldberryRiverDaughter.GoldberryRiverDaughterFromEffect", move_from),
    Handler::effect("GoldberryRiverDaughter.GoldberryRiverDaughterToEffect", move_to),
];

/// Moves one counter of each kind on the target permanent that is not already on Goldberry onto Goldberry.
fn move_from(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_id = cx.source_id();
    let Some(from_id) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(from_id).zone != Zone::Battlefield {
        return Some(());
    }
    let on_to: Vec<String> = game.obj(to_id).counters.iter().filter(|(_, n)| *n > 0).map(|(k, _)| k.clone()).collect();
    let mut names: Vec<String> = Vec::new();
    for (k, n) in &game.obj(from_id).counters {
        if *n > 0 && !on_to.contains(k) && !names.contains(k) {
            names.push(k.clone());
        }
    }
    if names.is_empty() {
        return Some(());
    }
    let names = java_hash_order(names);
    for name in names {
        if let Some((_, count)) = game.obj_mut(from_id).counters.iter_mut().find(|(k, _)| k == &name) {
            *count -= 1;
        }
        game.obj_mut(from_id).counters.retain(|(_, n)| *n > 0);
        add_counters_by(game, to_id, &name, 1, Some(you));
    }
    Some(())
}

/// Prompts for one or more counters on Goldberry to move onto the target permanent; if any are moved, draws a card.
fn move_to(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let from_id = cx.source_id();
    let Some(to_id) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(to_id).zone != Zone::Battlefield {
        return Some(());
    }
    let mut counters: Vec<(String, i32)> =
        game.obj(from_id).counters.iter().filter(|(_, n)| *n > 0).cloned().collect();
    if counters.is_empty() {
        return Some(());
    }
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
        (1, total_max),
        labels,
        "Choose counters",
        "Move counters",
    )?;
    let mut moved = false;
    for (i, amount) in choices.into_iter().enumerate() {
        if amount > 0 {
            let name = counters[i].0.clone();
            let added = add_counters_by(game, to_id, &name, amount, Some(you));
            if added > 0 {
                moved = true;
            }
            if let Some((_, count)) = game.obj_mut(from_id).counters.iter_mut().find(|(k, _)| k == &name) {
                *count -= amount;
            }
            game.obj_mut(from_id).counters.retain(|(_, n)| *n > 0);
        }
    }
    if moved {
        draw(game, you, 1);
    }
    Some(())
}
