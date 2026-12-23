//! Blood Frenzy: `BloodFrenzyCastRestriction` allows casting this spell only during the declare attackers or declare
//! blockers step (before the combat damage step).

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "BloodFrenzy.BloodFrenzyCastRestriction",
    Rule::CantCast(cant_cast),
)
.in_any_zone()];

fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    id == cx.source
        && !matches!(
            game.step,
            Some(Step::DeclareAttackers | Step::DeclareBlockers)
        )
}
