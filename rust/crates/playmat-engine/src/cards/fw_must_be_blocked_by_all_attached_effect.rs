//! `MustBeBlockedByAllAttachedEffect`: all creatures able to block the attached creature do so.
//! Covers the 1-arg `(AttachmentType)` overload rejected by `transpile.py`.

use super::*;

const REQUIRE: &[Require] = &[Require::MustBlock(must_block_attached)];

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "MustBeBlockedByAllAttachedEffect",
    applies,
    REQUIRE,
)
.args(&["duration", "one_of:AttachmentType.AURA|AttachmentType.EQUIPMENT"])];

fn applies(game: &Game, cx: &StaticCx, _blocker: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source).is_some()
}

fn must_block_attached(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    game.attached(cx.source) == Some(attacker)
}
