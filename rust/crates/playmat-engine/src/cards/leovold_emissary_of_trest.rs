//! Leovold, Emissary of Trest: "Each opponent can't draw more than one card each turn. Whenever you or a permanent
//! you control becomes the target of a spell or ability an opponent controls, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LeovoldEmissaryOfTrest.LeovoldEmissaryOfTrestEffect",
    &[EventType::DrawCard],
    opponent_already_drew,
    stop,
)];

/// Matches when an opponent who has already drawn a card this turn would draw another card.
fn opponent_already_drew(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && cx.opponent(ev.player)
        && game.player(ev.player).drawn >= 1
}

/// Replaces the forbidden draw with nothing.
fn stop(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
