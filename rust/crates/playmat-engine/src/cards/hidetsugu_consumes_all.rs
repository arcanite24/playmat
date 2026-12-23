//! Hidetsugu Consumes All / Vessel of the All-Consuming: "Whenever Vessel of the All-Consuming deals damage to a
//! player, if it has dealt 10 or more damage to that player this turn, they lose the game."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("HidetsuguConsumesAll.VesselOfTheAllConsumingCondition", dealt_ten_or_more)];

fn dealt_ten_or_more(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(item) = game.stack.last() else { return false };
    let Some(Target::Player(p)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    let src_zcc = game.obj(source).zcc;
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| d.source == source && d.source_zcc == src_zcc && d.to == Target::Player(*p))
        .map(|d| d.amount)
        .sum();
    total >= 10
}
