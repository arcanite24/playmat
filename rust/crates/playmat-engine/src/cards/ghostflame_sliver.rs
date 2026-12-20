//! Ghostflame Sliver: "All Slivers are colorless."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "GhostflameSliver.GhostflameSliverEffect",
    is_sliver,
    Layer::Color(colorless),
)];

/// Matches all Sliver permanents on the battlefield while Ghostflame Sliver remains on the battlefield.
fn is_sliver(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_subtype(id, "Sliver")
}

/// Replaces all colors with colorless in Layer 5.
fn colorless(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Vec::new(), true))
}
