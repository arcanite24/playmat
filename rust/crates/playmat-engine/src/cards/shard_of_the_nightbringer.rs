//! Shard of the Nightbringer: "Flying. Drain Life -- When Shard of the Nightbringer enters the battlefield, if you
//! cast it, target opponent loses half their life, rounded up. You gain life equal to the life lost this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShardOfTheNightbringer.ShardOfTheNightbringerEffect", apply)];

/// Target opponent loses half their life, rounded up, and the controller gains that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let life = game.player(opp).life;
    if life <= 0 {
        return Some(());
    }
    let amount = (life as u32).div_ceil(2) as i32;
    let before = game.player(opp).life;
    lose_life_by(game, opp, amount, Some(cx.source_id()), false);
    let life_lost = (before - game.player(opp).life).max(0);
    if life_lost > 0 {
        gain_life(game, cx.controller(), life_lost);
    }
    Some(())
}
