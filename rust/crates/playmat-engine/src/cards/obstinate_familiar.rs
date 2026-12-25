//! Obstinate Familiar: "If you would draw a card, you may skip that draw instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ObstinateFamiliar.ObstinateFamiliarReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    choose_use(game, d, cx.controller, "Skip this draw?")
}
