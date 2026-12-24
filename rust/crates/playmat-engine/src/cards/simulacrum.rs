//! Simulacrum: "You gain life equal to the damage dealt to you this turn. Simulacrum deals damage to target creature
//! you control equal to the damage dealt to you this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Simulacrum.SimulacrumAmount", damage_received)];

fn damage_received(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Player(you))
        .map(|d| d.amount)
        .sum()
}
