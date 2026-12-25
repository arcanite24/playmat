//! Grand Architect: "{U}: Target artifact creature becomes blue until end of turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("GrandArchitect.GrandArchitectEffect", affects, Layer::Color(color))];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
}

fn color(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::U], true))
}
