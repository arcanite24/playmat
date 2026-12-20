//! `BecomesColorSourceEffect(color, Duration.EndOfTurn)` (Ancient Kavu, Blazing Blade Askari, Raging Spirit):
//! sets the source permanent's color until end of turn (Layer 5). The transpiler handles the 1-arg choice form
//! and 2-arg WUBRG forms natively; this covers `ObjectColor.COLORLESS` as well as WUBRG for `Duration.EndOfTurn`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BecomesColorSourceEffect",
    is_this,
    Layer::Color(set_color),
)
.on_start(capture_source)
.args(&[
    "one_of:ObjectColor.COLORLESS|ObjectColor.WHITE|ObjectColor.BLUE|ObjectColor.BLACK|ObjectColor.RED|ObjectColor.GREEN",
    "one_of:Duration.EndOfTurn",
])];

/// Captures the source permanent and its zone-change count when the effect resolves.
fn capture_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = game.obj(cx.source).zcc;
    Some(vec![(Target::Obj(cx.source), zcc)])
}

/// Applies only while the source remains the same permanent on the battlefield.
fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Replaces all colors of the source with the configured color (empty list for colorless).
fn set_color(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    let colors = match cx.args.first().map(|a| a.trim()) {
        Some("ObjectColor.COLORLESS") => Vec::new(),
        Some("ObjectColor.WHITE") => vec![Color::W],
        Some("ObjectColor.BLUE") => vec![Color::U],
        Some("ObjectColor.BLACK") => vec![Color::B],
        Some("ObjectColor.RED") => vec![Color::R],
        Some("ObjectColor.GREEN") => vec![Color::G],
        _ => return None,
    };
    Some((colors, true))
}
