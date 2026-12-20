//! Dawn of a New Age: "Dawn of a New Age enters with a hope counter on it for each creature you control. At the
//! beginning of your end step, remove a hope counter from Dawn of a New Age. If you do, draw a card. Then if Dawn of
//! a New Age has no hope counters on it, sacrifice it and you gain 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DawnOfANewAge.DawnOfANewAgeEffect", apply)];

/// Removes a hope counter to draw a card; if no hope counters remain, sacrifices Dawn of a New Age and gains 4 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let you = cx.controller();
    let mut num_counters = game.obj(src).counter("hope");
    if num_counters >= 1 {
        let ob = game.obj_mut(src);
        ob.add_counters("hope", -1);
        ob.counters.retain(|(_, k)| *k > 0);
        draw(game, you, 1);
        num_counters -= 1;
    }
    if num_counters == 0 {
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
        gain_life(game, you, 4);
    }
    Some(())
}
