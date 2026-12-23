//! Greenhilt Trainee: "{T}: Target creature gets +4/+4 until end of turn. Activate only if Greenhilt Trainee's
//! power is 4 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("GreenhiltTrainee.GreenhiltTraineeCondition", power_ge_4)];

fn power_ge_4(game: &Game, _you: Seat, src: ObjId) -> bool {
    game.obj(src).zone == Zone::Battlefield && game.power_toughness(src).0 >= 4
}
