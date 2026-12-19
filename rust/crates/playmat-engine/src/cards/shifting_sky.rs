//! Shifting Sky: "As Shifting Sky enters, choose a color. All nonland permanents are the chosen color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ShiftingSky.ShiftingSkyEffect",
    nonland_permanent,
    Layer::Color(set_chosen_color),
)];

/// Matches all nonland permanents while Shifting Sky is on the battlefield with a chosen color.
fn nonland_permanent(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    super::hall_of_triumph::chosen_color(game, cx.source).is_some()
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && !game.has_type(id, CardType::Land)
}

/// Replaces all colors with the color chosen as Shifting Sky entered (layer 5).
fn set_chosen_color(game: &Game, cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    let c = super::hall_of_triumph::chosen_color(game, cx.source)?;
    Some((vec![c], true))
}
