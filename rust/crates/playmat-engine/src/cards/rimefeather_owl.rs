//! Rimefeather Owl: "Flying. Rimefeather Owl's power and toughness are each equal to the number of snow permanents on
//! the battlefield. {1}{S}: Put an ice counter on target permanent. Permanents with ice counters on them are snow."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "RimefeatherOwl.RimefeatherOwlEffect",
    matches_filter,
    Layer::SuperType(add_snow),
)
.args(&["while_on_battlefield", "filter"])];

/// Matches permanents on the battlefield matching the constructor's filter (permanents with ice counters on them).
fn matches_filter(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && cx.matches(game, 0, id)
}

/// Adds the Snow supertype in Layer 4.
fn add_snow(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["SNOW".into()]
}
