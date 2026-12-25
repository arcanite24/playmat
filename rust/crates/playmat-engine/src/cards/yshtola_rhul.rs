//! Y'shtola Rhul: "At the beginning of your end step, exile target creature you control, then return it to the
//! battlefield under its owner's control. Then if it's the first end step of the turn, there is an additional end
//! step after this step."

use super::*;

const EXTRA_END_KEY: &str = "YshtolaRhul.extra_end";

pub const HANDLERS: &[Handler] = &[Handler::effect("YshtolaRhul.YshtolaRhulEffect", apply)];

/// If this is the first end step of the turn, schedule an additional end step after this step.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    if game.step != Some(Step::EndTurn) {
        return Some(());
    }
    // Matches `YshtolaRhul.java:63` (`getPhase(TurnPhase.END).getCount() != 0`): only during the first end step
    // of the turn, not during an additional end step after the extra phase was already popped from `extra_phases`.
    let turn = game.turn as i32;
    let already_added = game.watch.card_watch.iter().any(|(k, _, t)| k == EXTRA_END_KEY && *t == turn);
    if !already_added {
        game.watch.card_watch.push((EXTRA_END_KEY.to_string(), ObjId(0), turn));
        game.extra_phases.push((active, Step::EndTurn, None, false));
    }
    Some(())
}
