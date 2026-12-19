//! Cover of Winter: "Cumulative upkeep {S}. If a creature would deal combat damage to you and/or one or more
//! creatures you control, prevent X of that damage, where X is the number of age counters on Cover of Winter.
//! {S}: Put an age counter on Cover of Winter."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CoverOfWinter.CoverOfWinterEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable combat damage to you or a creature you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, true) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| {
            game.obj(t).zone == Zone::Battlefield
                && game.has_type(t, CardType::Creature)
                && game.obj(t).controller == cx.controller
        }),
        _ => false,
    }
}

/// Non-consumable dynamic prevention matching Java's `PreventionEffectImpl` with `CountersSourceCount(AGE)`.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let n = game.obj(cx.source).counter("age").max(0);
    cx.prevent(ev, n);
    false
}
