//! Darkest Hour: "All creatures are black."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("DarkestHour.DarkestHourEffect", is_creature, Layer::Color(set_black))];

/// Matches every creature on the battlefield while Darkest Hour remains on the battlefield.
fn is_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

/// Replaces all colors with black in Layer 5.
fn set_black(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], true))
}
