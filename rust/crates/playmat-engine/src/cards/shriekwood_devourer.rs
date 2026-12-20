//! Shriekwood Devourer: "Trample. Whenever you attack with one or more creatures, untap up to X lands, where X is
//! the greatest power among those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShriekwoodDevourer.ShriekwoodDevourerEffect", apply)];

/// Untaps up to X lands, where X is the greatest power among the attacking creatures from the trigger event.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx
        .objs(0)
        .into_iter()
        .filter(|&o| game.obj(o).zone == Zone::Battlefield)
        .map(|o| game.power_toughness(o).0)
        .max()
        .unwrap_or(0);
    if x > 0 {
        cx.run(game, d, &[EffectDef::UntapLandsEffect { amount: x as usize, only_controlled: false }]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
