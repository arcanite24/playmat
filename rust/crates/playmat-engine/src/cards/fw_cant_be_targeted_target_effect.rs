//! `CantBeTargetedTargetEffect(filterSource, Duration.EndOfTurn, targetController)`: prevents the
//! targeted permanent(s) from being targeted this turn by spells or abilities controlled by matching
//! players whose source object matches `filterSource` (Vines of Vastwood).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "CantBeTargetedTargetEffect",
    Rule::CantBeTargeted(blocked),
)
.args(&[
    "filter",
    "one_of:Duration.EndOfTurn",
    "one_of:TargetController.OPPONENT|TargetController.YOU|TargetController.ANY",
])];

/// `TARGET`: true when `id` is a captured target (same zone-change count), `seat` satisfies
/// `TargetController`, and `src` matches `filters[0]`.
fn blocked(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, src: ObjId) -> bool {
    let targeted = cx
        .targets
        .iter()
        .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(id).zcc == *zcc));
    if !targeted {
        return false;
    }
    let who_ok = match cx.args.get(2).map(|s| s.trim()) {
        Some("TargetController.OPPONENT") => cx.opponent(seat),
        Some("TargetController.YOU") => seat == cx.controller,
        _ => true,
    };
    who_ok && cx.matches(game, 0, src)
}
