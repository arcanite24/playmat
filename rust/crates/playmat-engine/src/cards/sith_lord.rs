//! Sith Lord: "Sith Lord enters the battlefield with X +1/+1 counters on it, where X is the total life lost by your
//! opponents this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SithLord.SithLordEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let oll: i32 = game.opponents_of(you).into_iter().map(|p| game.player(p).life_lost).sum();
    if oll > 0 {
        add_entering_counters_by(game, cx.source_id(), "+1/+1", oll, Some(you));
    }
    Some(())
}
