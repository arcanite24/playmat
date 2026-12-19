//! Within Range: "When Within Range enters, create two 1/1 red Warrior creature tokens.
//! Whenever you attack, each opponent loses life equal to the number of creatures attacking them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WithinRange.WithinRangeEffect", apply)];

/// Causes each living opponent to lose life equal to the number of creatures currently attacking them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for k in 1..seats {
        let opp = (you + k) % seats;
        if game.player(opp).lost {
            continue;
        }
        let count = game
            .combat_groups
            .iter()
            .filter(|g| {
                g.left.is_none()
                    && game.obj(g.attacker).attacking == Some(opp)
                    && game.obj(g.attacker).attacking_pw.is_none()
            })
            .count() as i32;
        if count > 0 {
            lose_life(game, opp, count);
        }
    }
    Some(())
}
