//! Bloodshot Trainee: "{T}: Bloodshot Trainee deals 4 damage to target creature. Activate only if Bloodshot
//! Trainee's power is 4 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BloodshotTrainee.BloodshotTraineeCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield && game.power_toughness(source).0 >= 4
}
