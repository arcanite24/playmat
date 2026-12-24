//! One with the Kami: "Whenever enchanted creature or another modified creature you control dies, create X 1/1
//! colorless Spirit creature tokens, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("OneWithTheKami.OneWithTheKamiValue", died_power)];

fn died_power(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some((died, _)) = game.resolving_item.as_ref().and_then(|i| i.died) else {
        return 0;
    };
    game.obj(died).power_lki.unwrap_or(0)
}
