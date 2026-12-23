//! Well-Laid Plans: "Prevent all damage that would be dealt to a creature by another creature if they share a color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WellLaidPlans.WellLaidPlansPreventionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Applies to preventable damage dealt to a creature by a creature that shares a color with it.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePermanent || !cx.preventable(ev, false) || ev.amount <= 0 {
        return false;
    }
    let (Some(src), Some(tgt)) = (ev.source, ev.target) else { return false };
    if !game.has_type(src, CardType::Creature) || !game.has_type(tgt, CardType::Creature) {
        return false;
    }
    let sc = game.colors(src);
    let tc = game.colors(tgt);
    sc.iter().any(|c| tc.contains(c))
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
