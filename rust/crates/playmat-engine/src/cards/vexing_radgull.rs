//! Vexing Radgull: "Flying. Whenever Vexing Radgull deals combat damage to a player, that player gets two rad
//! counters if they don't have any rad counters. Otherwise, proliferate."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VexingRadgull.VexingRadgullEffect", apply)];

/// Gives the damaged player two rad counters if they have none; otherwise proliferates for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let rad: i32 = game.player(p).counters.iter().filter(|(n, _)| n == "rad").map(|(_, k)| *k).sum();
    if rad == 0 {
        let counters = &mut game.player_mut(p).counters;
        match counters.iter_mut().find(|(n, _)| n == "rad") {
            Some((_, k)) => *k += 2,
            None => counters.push(("rad".to_string(), 2)),
        }
        return Some(());
    }
    proliferate(game, d, cx.controller()).then_some(())
}
