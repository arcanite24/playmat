//! Gerrard's Verdict: "Target player discards two cards. You gain 3 life for each land card discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GerrardsVerdict.GerrardsVerdictEffect", apply)];

/// Has the target player discard two cards, then the controller gains 3 life for each land card discarded this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let discarded = discard(game, d, target, 2);
    if d.stopped() {
        return None;
    }
    let lands = discarded.iter().filter(|&&c| game.obj(c).def.is(CardType::Land)).count() as i32;
    if lands > 0 {
        gain_life(game, cx.controller(), lands * 3);
    }
    Some(())
}
