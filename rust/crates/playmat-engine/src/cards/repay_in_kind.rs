//! Repay in Kind: "Each player's life total becomes the lowest life total among all players."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RepayInKind.RepayInKindEffect", apply)];

/// Sets each active player's life total to the lowest life total among all active players (as life gain or loss).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> = (0..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    let lowest = players.iter().map(|&p| game.player(p).life).min().unwrap_or(0);
    for p in players {
        let cur = game.player(p).life;
        if lowest > cur {
            gain_life(game, p, lowest - cur);
        } else if lowest < cur {
            lose_life_by(game, p, cur - lowest, Some(cx.source_id()), false);
        }
    }
    Some(())
}
