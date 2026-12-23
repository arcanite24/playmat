//! Sulfuric Vortex: "If a player would gain life, that player gains no life instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SulfuricVortex.SulfuricVortexReplacementEffect",
    &[EventType::GainLife],
    applies,
    replace,
)];

fn applies(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    true
}

fn replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
