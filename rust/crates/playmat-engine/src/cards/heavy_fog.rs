//! Heavy Fog: "Cast this spell only during the declare attackers step and only if you've been attacked this step.
//! Prevent all damage that would be dealt to you this turn by attacking creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HeavyFog.HeavyFogEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable positive damage to you from an attacking creature (including one that just left the battlefield).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.player == cx.controller
        && ev.amount > 0
        && ev.source.is_some_and(|s| {
            (game.obj(s).zone == Zone::Battlefield || game.lookback.contains(&s))
                && game.has_type(s, CardType::Creature)
                && game.obj(s).attacking.is_some()
        })
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
