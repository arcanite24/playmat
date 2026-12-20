//! Thran Lens: "All permanents are colorless."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ThranLens.ThranLensEffect",
    on_battlefield,
    Layer::Color(colorless),
)];

/// Matches every permanent on the battlefield while Thran Lens remains on the battlefield.
fn on_battlefield(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all colors with colorless (layer 5).
fn colorless(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Vec::new(), true))
}
