//! Poultrygeist: "Whenever a creature dies, you may roll a six-sided die. If you roll a 1, sacrifice Poultrygeist.
//! Otherwise, put a +1/+1 counter on Poultrygeist."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Poultrygeist.PoultrygeistEffect", apply)];

/// Rolls a d6; on a 1 sacrifices the source, otherwise puts a +1/+1 counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let result = roll_die(game, you, 6, src);
    if cx.source_on_battlefield(game) {
        if result == 1 {
            sacrifice(game, src);
        } else {
            put_counters(game, src, "+1/+1", 1, you);
        }
    }
    Some(())
}
