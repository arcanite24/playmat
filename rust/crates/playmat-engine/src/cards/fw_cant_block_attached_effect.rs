//! `CantBlockAttachedEffect(attachmentType, duration[, filter])`: prevents the attached creature
//! from blocking (optionally only blocking attackers matching `filter`), either as a static ability
//! (`Duration.WhileOnBattlefield`, Spectral Grasp) or as a resolving effect capturing the attached
//! permanent until cleanup (`Duration.EndOfTurn`, Manacles of Decay).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CantBlockAttachedEffect",
    applies,
    &[Restrict::CantBlock(cant_block)],
)
.on_start(capture_attached)
.args(&[
    "one_of:AttachmentType.AURA|AttachmentType.EQUIPMENT",
    "one_of:Duration.WhileOnBattlefield|Duration.EndOfTurn",
    "filter",
])];

fn is_end_of_turn(cx: &StaticCx) -> bool {
    cx.args.get(1).is_some_and(|a| a.trim() == "Duration.EndOfTurn")
}

/// For `Duration.EndOfTurn`, locks onto the permanent attached when the effect resolves (`FixedTarget`
/// in Java's `init`).
fn capture_attached(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if is_end_of_turn(cx) {
        if let Some(id) = game.attached(cx.source) {
            return Some(vec![(Target::Obj(id), game.obj(id).zcc)]);
        }
    }
    Some(Vec::new())
}

/// Applies to the captured permanent for `Duration.EndOfTurn`, or the currently attached permanent
/// for `Duration.WhileOnBattlefield`.
fn applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    if is_end_of_turn(cx) {
        cx.target_obj(game, 0) == Some(permanent)
    } else {
        game.attached(cx.source) == Some(permanent)
    }
}

/// Stops blocking any attacker when no filter was passed, or attackers matching `filters[0]`.
fn cant_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    cx.filters
        .first()
        .is_none_or(|f| game.filter_matches(f, cx.controller, Some(cx.source), attacker))
}
