//! Phyrexian Hydra: "If damage would be dealt to Phyrexian Hydra, prevent that damage. Put a -1/-1 counter on
//! Phyrexian Hydra for each 1 damage prevented this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PhyrexianHydra.PhyrexianHydraEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target == Some(cx.source) && ev.amount > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "-1/-1", prevented, Some(cx.controller));
    }
    false
}
