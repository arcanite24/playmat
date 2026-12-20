//! Celestial Convergence: "... If there are no omen counters on this enchantment, the player with the highest life
//! total wins the game. If two or more players are tied for highest life total, the game is a draw."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CelestialConvergence.CelestialConvergenceEffect", apply)];

/// Checks omen counters (using last-known counters if the enchantment left the battlefield). If zero remain, either
/// declares a draw on a tie for highest life total or awards the win to the unique highest-life player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let o = game.obj(cx.source_id());
    let omen = if cx.source_on_battlefield(game) {
        o.counter("omen")
    } else {
        o.lki_counters.iter().filter(|(k, _)| k == "omen").map(|(_, n)| *n).sum()
    };
    if omen > 0 {
        return Some(());
    }
    let living: Vec<Seat> = (0..game.seats()).filter(|&s| !game.player(s).lost).collect();
    let Some(high_life) = living.iter().map(|&s| game.player(s).life).max() else {
        return Some(());
    };
    let leaders: Vec<Seat> = living.iter().copied().filter(|&s| game.player(s).life == high_life).collect();
    if leaders.len() > 1 {
        for seat in living {
            game.player_mut(seat).drew = true;
            if log::kept(game) {
                log::inform(game, format!("For {} the game is a draw.", log::player(seat)));
            }
        }
        game.over = true;
    } else if let Some(&winner) = leaders.first() {
        win_game(game, winner);
    }
    Some(())
}
