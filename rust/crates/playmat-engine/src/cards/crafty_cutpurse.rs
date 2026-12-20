//! Crafty Cutpurse: "When Crafty Cutpurse enters the battlefield, each token that would be created under an
//! opponent's control this turn is created under your control instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CraftyCutpurse.CraftyCutpurseReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace,
)];

/// Matches any token creation event for an opponent of this effect's controller.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::CreateToken && cx.opponent(ev.player)
}

/// Redirects the token creation event to this effect's controller without skipping creation.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.player = cx.controller;
    false
}
