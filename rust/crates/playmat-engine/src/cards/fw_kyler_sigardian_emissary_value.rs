//! `KylerSigardianEmissaryValue`: total number of counters on the source permanent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("KylerSigardianEmissaryValue", calc)];

fn calc(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return 0;
    }
    o.counters.iter().map(|(_, n)| (*n).max(0)).sum()
}
