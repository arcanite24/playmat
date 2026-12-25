//! You Look Upon the Tarrasque: "Choose one --
//! - Run and Hide -- Prevent all combat damage that would be dealt to you and creatures you control this turn.
//! - Gather Your Courage -- Target creature gets +5/+5 and gains indestructible until end of turn. All creatures your
//!   opponents control able to block that creature this turn do so."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "YouLookUponTheTarrasque.YouLookUponTheTarrasqueEffect",
    applies,
    &[Require::MustBlock(must_block)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(attacker) = cx.target_obj(game, 0) else {
        return false;
    };
    let ao = game.obj(attacker);
    let po = game.obj(id);
    ao.zone == Zone::Battlefield
        && ao.attacking.is_some()
        && po.zone == Zone::Battlefield
        && po.controller != cx.controller
        && game.has_type(id, CardType::Creature)
        && can_block(game, id, attacker)
}

fn must_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(attacker)
}
