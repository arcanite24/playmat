//! Spitting Dilophosaurus: "Whenever Spitting Dilophosaurus enters the battlefield or attacks, put a -1/-1 counter
//! on up to one target creature. Creatures your opponents control with -1/-1 counters on them can't block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "SpittingDilophosaurus.SpittingDilophosaurusRestrictionEffect",
    applies,
    &[Restrict::CantBlock(always)],
)];

fn applies(game: &Game, cx: &StaticCx, blocker: ObjId) -> bool {
    let o = game.obj(blocker);
    o.zone == Zone::Battlefield
        && cx.opponent(o.controller)
        && game.has_type(blocker, CardType::Creature)
        && o.counter("-1/-1") > 0
}

fn always(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
