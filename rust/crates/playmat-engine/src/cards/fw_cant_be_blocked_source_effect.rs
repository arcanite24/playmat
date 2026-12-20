//! `CantBeBlockedSourceEffect(Duration.EndOfCombat)`: "{this} can't be blocked this combat"
//! (Ma Chao, Western Warrior; Yuan Shao's Infantry). `Duration.EndOfTurn` and `WhileOnBattlefield`
//! are handled directly by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "CantBeBlockedSourceEffect",
    applies,
    &[Restrict::CantBeBlocked(always)],
)
.args(&["one_of:Duration.EndOfCombat"])
.on_start(snapshot_source)];

/// Snapshots the source object and its zone-change count when the effect resolves so zone changes
/// end the restriction cleanly (rule 400.7).
fn snapshot_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    Some(vec![(Target::Obj(cx.source), game.obj(cx.source).zcc)])
}

/// Matches the source permanent. Resolved effects last until the turn's cleanup, matching
/// `forgestoker_dragon.rs` and `flummoxed_cyclops.rs` (blocking only happens in combat, so only an
/// additional combat phase would differ).
fn applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    if let Some((Target::Obj(_), _)) = cx.targets.first() {
        cx.target_obj(game, 0) == Some(attacker) && game.obj(attacker).zone == Zone::Battlefield
    } else {
        attacker == cx.source
    }
}

fn always(_game: &Game, _cx: &StaticCx, _attacker: ObjId, _blocker: ObjId) -> bool {
    true
}
