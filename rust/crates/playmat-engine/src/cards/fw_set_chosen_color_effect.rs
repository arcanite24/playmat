//! `SetChosenColorEffect`: the source permanent is the chosen color (Layer 5).
//! Reads the `"chosen color"` info entry written by `ChooseColorEffect` (`"Chosen color: <Name>"`).

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SetChosenColorEffect",
    affects,
    Layer::Color(set_color),
)];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn set_color(game: &Game, cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    let (_, text) = game.obj(cx.source).info.iter().find(|(k, _)| k == "chosen color")?;
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let idx = names
        .iter()
        .position(|n| text.contains(&format!("Chosen color: {n}")))?;
    Some((vec![Color::ALL[idx]], true))
}
