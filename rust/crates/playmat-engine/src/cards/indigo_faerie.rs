//! Indigo Faerie: "Flying. {U}: Target permanent becomes blue in addition to its other colors until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "IndigoFaerie.BecomesBlueTargetEffect",
    is_target,
    Layer::Color(add_blue),
)];

/// Matches the targeted permanent while it remains the same object on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Adds blue in Layer 5 without replacing existing colors.
fn add_blue(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::U], false))
}
