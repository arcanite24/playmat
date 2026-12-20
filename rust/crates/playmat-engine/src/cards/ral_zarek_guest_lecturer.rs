//! Ral Zarek, Guest Lecturer, -7: "Flip five coins. Target opponent skips their next X turns, where X is the number
//! of coins that came up heads."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RalZarekGuestLecturer.RalZarekGuestLecturerEffect", apply)];

/// `player.flipCoins(source, game, 5, false)`: flips five coins (unwinnable, no "Heads or tails?" prompt) and counts
/// heads; the target opponent skips their next `count` turns.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut count: usize = 0;
    for _ in 0..5 {
        let result = game.rng.next_boolean();
        if log::kept(game) {
            let name = if result { "Heads" } else { "Tails" };
            let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
            log::inform(game, format!("{} flipped {}{}", log::player(you), name, from));
        }
        if result {
            count += 1;
        }
    }
    let Some(opponent) = cx.player(0) else { return Some(()) };
    if log::kept(game) {
        log::inform(game, format!("{} skips their next {} turns.", log::player(opponent), count));
    }
    for _ in 0..count {
        game.skip_turns.push(opponent);
    }
    Some(())
}
