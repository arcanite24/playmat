//! Nissa Revane: "+1: You gain 2 life for each Elf you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NissaRevane.NissaRevaneGainLifeEffect", apply)];

/// Gains 2 life for each active Elf permanent the controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let elves = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && !game.obj(o).phased_out && game.has_subtype(o, "Elf"))
        .count() as i32;
    let life = 2 * elves;
    if life > 0 {
        gain_life(game, you, life);
    }
    Some(())
}
