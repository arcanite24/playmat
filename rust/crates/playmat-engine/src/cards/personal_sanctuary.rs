//! Personal Sanctuary: "During your turn, prevent all damage that would be dealt to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PersonalSanctuary.PersonalSanctuaryEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable damage to the controller during their own turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.player == cx.controller && game.active == Some(cx.controller)
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
