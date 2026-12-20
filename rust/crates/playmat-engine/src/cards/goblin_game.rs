//! Goblin Game: "Each player hides at least one item, then all players reveal them simultaneously. Each player loses
//! life equal to the number of items they revealed. The player who revealed the fewest items then loses half their
//! life, rounded up. If two or more players are tied for fewest, each loses half their life, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinGame.GoblinGameEffect", apply)];

/// Living players in turn order starting from `you`.
fn in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Each player secretly chooses a number in 1..=1000, loses that much life, and players tied for lowest lose half
/// their remaining life rounded up.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players = in_range(game, cx.controller());
    if players.is_empty() {
        return Some(());
    }
    let mut chosen: Vec<(Seat, i32)> = Vec::with_capacity(players.len());
    for p in players {
        let n = loop {
            match ask(game, d, p, &Query::Amount { min: 1, max: 1000 }) {
                Answer::Int(n) if (1..=1000).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        chosen.push((p, n));
    }
    let lowest = chosen.iter().map(|(_, n)| *n).min().unwrap_or(0);
    for &(p, n) in &chosen {
        if log::kept(game) {
            log::inform(game, format!("{} chose {}", log::player(p), n));
        }
        lose_life(game, p, n);
    }
    for &(p, n) in &chosen {
        if n > lowest {
            continue;
        }
        if log::kept(game) {
            log::inform(game, format!("{} chose the lowest number", log::player(p)));
        }
        let amount = ((game.player(p).life as f32) / 2.0).ceil() as i32;
        if amount > 0 {
            lose_life(game, p, amount);
        }
    }
    Some(())
}
