//! Brace for Impact: "Prevent all damage that would be dealt to target multicolored creature this turn. For each
//! 1 damage prevented this way, put a +1/+1 counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BraceForImpact.BraceForImpactPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage that would be dealt to the targeted creature while it is still that permanent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target.is_some() && cx.target_obj(game, 0) == ev.target
}

/// Prevents all of the damage and puts that many +1/+1 counters on the creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(target) = cx.target_obj(game, 0) {
            if game.obj(target).zone == Zone::Battlefield {
                add_counters_by(game, target, "+1/+1", prevented, Some(cx.controller));
            }
        }
    }
    false
}
