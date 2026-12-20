//! Lulu, Stern Guardian: "Whenever an opponent attacks you, choose target creature attacking you. Put a stun counter
//! on that creature. {3}{U}: Proliferate."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("LuluSternGuardian.LuluSternGuardianPredicate", attacking_you),
    Handler::trigger(
        "LuluSternGuardian.LuluSternGuardianTriggeredAbility",
        "new AttacksYouTriggeredAbility(new AddCountersTargetEffect(CounterType.STUN.createInstance()))",
        any_batch,
    ),
];

/// Matches creatures directly attacking you (not a planeswalker you control).
fn attacking_you(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.attacking == Some(you) && o.attacking_pw.is_none()
}
