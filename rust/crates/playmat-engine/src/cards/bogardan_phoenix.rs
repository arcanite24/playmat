//! Bogardan Phoenix: "When this creature dies, exile it if it had a death counter on it. Otherwise, return it to the
//! battlefield under your control and put a death counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BogardanPhoenix.BogardanPhoenixEffect", apply)];

/// Uses last known information from leaving the battlefield to check for a death counter, matching the trigger's zcc.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).token || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let Some(left) = game.watch.left_battlefield.iter().rev().find(|l| l.id == src && l.zcc + 1 == cx.source.1) else {
        return Some(());
    };
    let had_death = left.counters.iter().any(|(name, n)| name == "death" && *n > 0);
    if had_death {
        game.move_to(src, Zone::Exile);
    } else {
        enter_battlefield(game, d, src, cx.controller(), false);
        if game.obj(src).zone == Zone::Battlefield {
            add_counters_by(game, src, "death", 1, Some(cx.controller()));
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
