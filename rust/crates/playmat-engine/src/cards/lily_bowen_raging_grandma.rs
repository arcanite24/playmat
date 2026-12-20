//! Lily Bowen, Raging Grandma: "At the beginning of your upkeep, double the number of +1/+1 counters on Lily Bowen if
//! its power is 16 or less. Otherwise, remove all but one +1/+1 counter from it, then you gain 1 life for each +1/+1
//! counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LilyBowenRagingGrandma.LilyBowenRagingGrandmaEffect", apply)];

/// Removes all but one +1/+1 counter from the source and gains 1 life for each counter removed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let count_before = game.obj(src).counter("+1/+1");
    if count_before <= 1 {
        return Some(());
    }
    let mut to_remove = count_before - 1;
    for (name, count) in &mut game.obj_mut(src).counters {
        if name == "+1/+1" && *count > 0 && to_remove > 0 {
            let take = (*count).min(to_remove);
            *count -= take;
            to_remove -= take;
        }
    }
    let count_after = game.obj(src).counter("+1/+1");
    let removed = (count_before - count_after).max(0);
    if removed > 0 {
        gain_life(game, cx.controller(), removed);
    }
    Some(())
}
