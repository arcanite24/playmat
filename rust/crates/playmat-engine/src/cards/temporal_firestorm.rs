//! Temporal Firestorm: "Choose up to X creatures and/or planeswalkers you control, where X is the number of times
//! this spell was kicked. Those permanents phase out." (`OneShotNonTargetEffect` with `TargetsCountAdjuster`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemporalFirestorm.OneShotNonTargetEffect", apply)
    .args(&["text", "text", "text"])
    .filters(&["filter"])];

/// Lets the controller choose up to `kicked_costs.len()` creatures and/or planeswalkers they control without
/// targeting, then phases those permanents out.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max = cx.item.kicked_costs.len();
    if max == 0 {
        return Some(());
    }
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.filter_matches(filter, you, Some(cx.source_id()), o))
        .collect();
    // `OneShotNonTargetEffect` uses `Targets.choose` -> `HumanPlayer.choose` with `TargetPermanent(0, count)`, which
    // still prompts once with an empty candidate list when `count >= 1` (`required == false`).
    let rule = item_rule(game, cx.item);
    let chosen = choose_in_rounds(game, d, you, &can, 0, max, &rule)?;
    for o in chosen {
        phase_out(game, o);
    }
    Some(())
}
