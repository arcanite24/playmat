//! Farrelite Priest: "{1}: Add {W}. If this ability has been activated four or more times this turn, sacrifice
//! Farrelite Priest at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FarrelitePriest.FarrelitePriestEffect", apply)];

/// Tracks how many times this mana ability has been activated this turn for this object instance.
/// On the 4th activation, schedules a delayed trigger to sacrifice the source at the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let turn = game.turn;
    let controller = cx.controller();
    // Use usize::MAX as a sentinel index because mana ability extra effects run without a stack ability index.
    game.abilities_resolved.retain(|r| r.3 == turn);
    game.abilities_resolved.push((src, usize::MAX, zcc, turn));
    let count = game
        .abilities_resolved
        .iter()
        .filter(|r| r.0 == src && r.1 == usize::MAX && r.2 == zcc && r.3 == turn)
        .count();
    if count == 4 {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice {this}.".into(),
            sacrifice: vec![(src, zcc)],
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: zcc,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
    }
    Some(())
}
