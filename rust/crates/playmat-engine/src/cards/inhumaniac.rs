//! Inhumaniac: "At the beginning of your upkeep, roll a six-sided die. On a 3 or 4, put a +1/+1 counter on
//! Inhumaniac. On a 5 or higher, put two +1/+1 counters on it. On a 1, remove all +1/+1 counters from Inhumaniac."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Inhumaniac.InhumaniacEffect", apply)];

/// Rolls a d6 and adds or removes +1/+1 counters on the source permanent according to the result.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let roll = roll_die(game, ctrl, 6, src);
    if roll == 3 || roll == 4 {
        put_counters(game, src, "+1/+1", 1, ctrl);
    } else if roll >= 5 {
        put_counters(game, src, "+1/+1", 2, ctrl);
    } else if roll == 1 && game.obj(src).counter("+1/+1") > 0 {
        game.obj_mut(src).counters.retain(|(name, _)| name != "+1/+1");
    }
    Some(())
}
