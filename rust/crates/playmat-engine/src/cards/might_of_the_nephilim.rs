//! Might of the Nephilim: "Target creature gets +2/+2 until end of turn for each of its colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "MightOfTheNephilim.MightOfTheNephilimValue",
    twice_target_colors,
)];

/// Returns twice the number of colors of the first targeted creature.
fn twice_target_colors(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Obj(id)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first()?.first().copied())
    else {
        return 0;
    };
    2 * game.colors(id).len() as i32
}
