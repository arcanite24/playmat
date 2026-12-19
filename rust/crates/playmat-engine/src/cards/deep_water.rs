//! Deep Water: "{U}: Until end of turn, if you tap a land you control for mana, it produces {U} instead of any other type."

use super::*;
use crate::card::{Color, Mana};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DeepWater.DeepWaterReplacementEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

/// `TAPPED_FOR_MANA` of a land you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|l| game.has_type(l, CardType::Land) && game.obj(l).controller == cx.controller)
}

/// Replaces all mana produced with that much `{U}`.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(m) = ev.mana.as_mut() {
        *m = Mana::of(Color::U, m.total());
    }
    false
}
