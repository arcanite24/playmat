//! Purity: "Flying. If noncombat damage would be dealt to you, prevent that damage. You gain life equal to the damage prevented this way. When Purity is put into a graveyard from anywhere, shuffle it into its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Purity.PurityEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable noncombat damage to you.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && !ev.combat && ev.player == cx.controller
}

/// Prevents all of the damage and gains that much life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        gain_life(game, cx.controller, prevented);
    }
    false
}
