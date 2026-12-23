//! Rimehorn Aurochs: "Trample. Whenever Rimehorn Aurochs attacks, it gets +1/+0 until end of turn for each other
//! attacking Aurochs. {2}{S}: Target creature blocks target creature this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "RimehornAurochs.RimehornAurochsEffect",
    applies,
    &[Require::MustBlock(must_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(blocker) = cx.target_obj(game, 0) else { return false };
    let Some(attacker) = cx.target_obj(game, 1) else { return false };
    id == blocker
        && game.obj(blocker).zone == Zone::Battlefield
        && game.obj(attacker).zone == Zone::Battlefield
}

fn must_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    cx.target_obj(game, 1) == Some(attacker)
}
