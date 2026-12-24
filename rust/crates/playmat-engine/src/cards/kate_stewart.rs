//! Kate Stewart: "Whenever Kate Stewart attacks, you may pay {8}. If you do, attacking creatures get +X/+X until
//! end of turn, where X is the number of time counters among permanents you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("KateStewart.KateStewartValue", time_counters)];

fn time_counters(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&p| !game.obj(p).phased_out && game.obj(p).controller == you)
        .map(|&p| game.obj(p).counter("time").max(0))
        .sum()
}
