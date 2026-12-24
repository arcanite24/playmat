//! Silent-Chant Zubera: "When Silent-Chant Zubera dies, you gain 2 life for each Zubera that died this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("SilentChantZubera.SilentChantZuberaDynamicValue", zuberas_died_twice)];

fn zuberas_died_twice(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.zuberas_died * 2
}
