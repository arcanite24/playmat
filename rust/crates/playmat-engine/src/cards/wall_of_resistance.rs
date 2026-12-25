//! Wall of Resistance: "Defender, flying. At the beginning of each end step, if Wall of Resistance was dealt damage
//! this turn, put a +0/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("WallOfResistance.WallOfResistanceCondition", was_dealt_damage)];

fn was_dealt_damage(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).damaged_by.0 == game.turn
}
