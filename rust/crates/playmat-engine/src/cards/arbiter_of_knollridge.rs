//! Arbiter of Knollridge: "Vigilance. When Arbiter of Knollridge enters, each player's life total becomes the
//! highest life total among all players."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArbiterOfKnollridge.ArbiterOfKnollridgeEffect", apply)];

/// Each player in range sets their life total to the highest life total among them (floored at 0, matching Java).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut max_life = 0;
    for &p in &players {
        let life = game.player(p).life;
        if max_life < life {
            max_life = life;
        }
    }
    for p in players {
        super::set_player_life_source_effect::set_life(game, p, max_life);
    }
    Some(())
}
