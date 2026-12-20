//! Temp of the Damned:
//! - "As Temp of the Damned enters the battlefield, roll a six-sided die. Temp of the Damned enters the battlefield
//!   with a number of funk counters on it equal to the result."
//! - "At the beginning of your upkeep, remove a funk counter from Temp of the Damned. If you can't, sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TempOfTheDamned.TempOfTheDamnedEffect", apply_enters),
    Handler::effect("TempOfTheDamned.TempOfTheDamnedUpkeepEffect", apply_upkeep),
];

/// Rolls a d6 and enters with that many funk counters.
fn apply_enters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let roll = roll_die(game, you, 6, src);
    if roll > 0 {
        add_entering_counters_by(game, src, "funk", roll, Some(you));
    }
    Some(())
}

/// Removes a funk counter from this permanent; if it has none, sacrifices it.
fn apply_upkeep(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(src).counter("funk") > 0 {
        game.obj_mut(src).add_counters("funk", -1);
    } else {
        sacrifice(game, src);
    }
    Some(())
}
