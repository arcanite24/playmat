//! Study the Classics: "Put a +1/+1 counter on target creature, then double the number of +1/+1 counters on it. You
//! gain life equal to the number of +1/+1 counters on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("StudyTheClassics.StudyTheClassicsValue", p1p1_counters)];

fn p1p1_counters(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Obj(id)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first()?.first())
        .copied()
    else {
        return 0;
    };
    if game.obj(id).zone == Zone::Battlefield {
        game.obj(id).counter("+1/+1")
    } else {
        0
    }
}
