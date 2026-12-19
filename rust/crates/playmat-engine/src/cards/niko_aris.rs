//! Niko Aris: "+1: Up to one target creature you control can't be blocked this turn. Whenever that creature deals damage
//! this turn, return it to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NikoAris.NikoArisDamageTriggeredAbility",
    "new DealsDamageToAnyTriggeredAbility(Zone.BATTLEFIELD, new ReturnToHandTargetEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false, false)",
    check,
)];

/// Matches when the creature that dealt damage is the exact `(ObjId, zcc)` targeted by the creating ability and
/// saved on `t.from_delayed` in `game.delayed_triggers`. Once resolving, allows the trigger to proceed.
fn check(game: &Game, t: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == t.card && r.ability == t.ability && r.from_delayed == t.from_delayed)
    {
        return true;
    }
    let Some(h) = t.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(target_zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    let Some(Target::Obj(source)) = t.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(source_zcc) = t.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    source == target && source_zcc == target_zcc
}
