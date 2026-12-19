//! Scrapbasket: "{1}: Scrapbasket becomes all colors until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Scrapbasket.BecomesAllColorsEffect",
    is_source,
    Layer::Color(all_colors),
)
.on_start(record_source)];

/// Captures the source permanent's identity and zone-change count when the effect resolves.
fn record_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone == Zone::Battlefield {
        Some(vec![(Target::Obj(cx.source), o.zcc)])
    } else {
        Some(Vec::new())
    }
}

/// Applies only while Scrapbasket remains the same permanent on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Sets the permanent to all five colors (layer 5).
fn all_colors(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Color::ALL.to_vec(), true))
}
