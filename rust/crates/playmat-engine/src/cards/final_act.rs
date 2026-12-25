//! Final Act: "Choose one or more: Destroy all creatures. Destroy all planeswalkers. Destroy all battles. Exile all
//! graveyards. Each opponent loses all counters."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FinalAct.FinalActEffect", lose_all_counters)];

fn lose_all_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for seat in 0..game.seats() {
        if seat != you {
            game.player_mut(seat).counters.clear();
        }
    }
    Some(())
}
