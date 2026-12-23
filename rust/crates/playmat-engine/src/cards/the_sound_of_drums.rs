//! The Sound of Drums: "If enchanted creature would deal combat damage to a permanent or player, it deals double
//! that damage instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TheSoundOfDrums.TheSoundOfDrumsEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !ev.combat {
        return false;
    }
    let Some(attached) = game.attached(cx.source) else { return false };
    ev.source == Some(attached)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
