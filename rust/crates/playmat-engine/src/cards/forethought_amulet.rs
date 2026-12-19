//! Forethought Amulet: "At the beginning of your upkeep, sacrifice Forethought Amulet unless you pay {3}.
//! If an instant or sorcery source would deal 3 or more damage to you, it deals 2 damage to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ForethoughtAmulet.ForethoughtAmuletEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// 3 or more damage to you from an instant or sorcery source.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
        && ev.amount >= 3
        && ev.source.is_some_and(|s| game.has_type(s, CardType::Instant) || game.has_type(s, CardType::Sorcery))
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 2;
    false
}
