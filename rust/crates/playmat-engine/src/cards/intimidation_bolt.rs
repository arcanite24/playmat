//! Intimidation Bolt: "Intimidation Bolt deals 3 damage to target creature. Other creatures can't attack this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "IntimidationBolt.IntimidationEffect",
    other_creatures,
    &[Restrict::CantAttack(always)],
)
.args(&["one_of:Duration.EndOfTurn"])];

fn other_creatures(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) != Some(id)
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
