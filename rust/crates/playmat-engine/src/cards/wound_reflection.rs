//! Wound Reflection: "At the beginning of each end step, each opponent loses life equal to the life they lost this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WoundReflection.WoundReflectionEffect", apply)];

/// Makes each opponent lose life equal to the amount of life they lost this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for i in 1..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let life_lost = game.player(p).life_lost;
        if life_lost > 0 {
            lose_life_by(game, p, life_lost, Some(src), false);
        }
    }
    Some(())
}
