//! `AttacksIfAbleAttachedEffect`: "Enchanted/equipped creature attacks (each combat / this turn) if able."
//! Static `Duration.WhileOnBattlefield` uses are also handled in `transpile.py`; this covers resolved uses such as
//! Nettling Curse's `Duration.EndOfTurn` activated ability.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "AttacksIfAbleAttachedEffect",
    applies,
    &[Require::MustAttack(always_true)],
)
.args(&[
    "one_of:Duration.EndOfTurn|Duration.WhileOnBattlefield",
    "one_of:AttachmentType.AURA|AttachmentType.EQUIPMENT",
])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
