//! Test of Faith: "Prevent the next 3 damage that would be dealt to target creature this turn. For each 1 damage
//! prevented this way, put a +1/+1 counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TestOfFaith.TestOfFaithPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage to the targeted creature while shield remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && cx.left(game, 3) > 0
        && ev.kind == EventType::DamagePermanent
        && ev.target.is_some()
        && cx.target_obj(game, 0) == ev.target
}

/// Prevents up to the remaining shield and puts that many +1/+1 counters on the creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 3);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        if let Some(target) = cx.target_obj(game, 0) {
            if game.obj(target).zone == Zone::Battlefield {
                let n = counters_to_add(game, target, "+1/+1", prevented, Some(cx.controller), false);
                if n > 0 {
                    game.obj_mut(target).add_counters("+1/+1", n);
                    note(game, EventKind::Counters, Some(cx.controller), None, Some(Target::Obj(target)), n);
                    counters_put_triggers(game, target, "+1/+1", n, Some(cx.controller));
                }
            }
        }
    }
    false
}
