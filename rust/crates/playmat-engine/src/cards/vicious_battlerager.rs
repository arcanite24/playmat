//! Vicious Battlerager: "When Vicious Battlerager enters, you take the initiative. Spiked Retribution - Whenever
//! Vicious Battlerager becomes blocked by a creature, that creature's controller loses 5 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ViciousBattlerager.ViciousBattleragerEffect", apply)];

/// The blocking creature's controller loses 5 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(blocker) = cx.obj(0) else { return Some(()) };
    let ctrl = game.obj(blocker).controller;
    lose_life(game, ctrl, 5);
    Some(())
}
