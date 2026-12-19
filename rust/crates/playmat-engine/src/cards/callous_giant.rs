//! Callous Giant: "If a source would deal 3 or less damage to Callous Giant, prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("CallousGiant.CallousGiantEffect", &[EventType::DamagePermanent], applies, replace)];

/// Preventable damage that would be dealt to Callous Giant.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target == Some(cx.source)
}

/// Prevents the damage when the amount is 3 or less.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount <= 3 {
        cx.prevent(ev, i32::MAX);
    }
    false
}
