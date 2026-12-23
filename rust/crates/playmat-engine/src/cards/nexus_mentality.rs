//! Nexus Mentality: "Choose one. If you control a commander as you cast this spell, you may choose both instead.
//! * Move all counters from target nonland permanent you control onto another target nonland permanent you control.
//! * Remove all counters from target nonland permanent you control. Draw a card for each counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NexusMentality.NexusMentalityMoveEffect", apply),
    Handler::effect("NexusMentality.NexusMentalityDrawEffect", remove_and_draw),
];

/// Moves all counters from the first target nonland permanent onto the second target nonland permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(from) = cx.obj(0) else { return Some(()) };
    let Some(to) = cx.obj(1) else { return Some(()) };
    if game.obj(from).zone != Zone::Battlefield || game.obj(to).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    let counters = game.obj(from).counters.clone();
    for (name, count) in counters {
        if count <= 0 {
            continue;
        }
        game.obj_mut(from).counters.retain(|(n, _)| n != &name);
        add_counters_by(game, to, &name, count, Some(controller));
    }
    Some(())
}

/// Removes all counters from the targeted nonland permanent and draws a card for each counter removed.
fn remove_and_draw(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let removed: i32 = game.obj(target).counters.iter().map(|(_, n)| (*n).max(0)).sum();
    game.obj_mut(target).counters.clear();
    if removed > 0 {
        draw(game, cx.controller(), removed as usize);
    }
    Some(())
}
