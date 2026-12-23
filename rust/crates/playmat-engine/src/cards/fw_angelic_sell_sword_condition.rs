//! `AngelicSellSwordCondition`: the source permanent (or its LKI) has power 6 or greater.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AngelicSellSwordCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let power = if o.zone == Zone::Battlefield {
        game.power_toughness(source).0
    } else if let Some(p) = o.power_lki {
        p
    } else {
        o.def.power.unwrap_or(0)
    };
    power >= 6
}
