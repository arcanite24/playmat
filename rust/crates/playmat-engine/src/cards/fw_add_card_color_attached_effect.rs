//! AddCardColorAttachedEffect: attached creature is the given color in addition to its other colors (Layer 5).

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AddCardColorAttachedEffect",
    affects,
    Layer::Color(add_color),
)
.args(&[
    "one_of:ObjectColor.WHITE|ObjectColor.BLUE|ObjectColor.BLACK|ObjectColor.RED|ObjectColor.GREEN",
    "one_of:AttachmentType.AURA|AttachmentType.EQUIPMENT",
])];

fn color_arg(cx: &StaticCx) -> Option<Color> {
    let name = cx.args.first()?.trim().strip_prefix("ObjectColor.")?;
    match name {
        "WHITE" => Some(Color::W),
        "BLUE" => Some(Color::U),
        "BLACK" => Some(Color::B),
        "RED" => Some(Color::R),
        "GREEN" => Some(Color::G),
        _ => None,
    }
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

fn add_color(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    let c = color_arg(cx)?;
    Some((vec![c], false))
}
