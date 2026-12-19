//! Sheltering Word: "Target creature you control gains hexproof until end of turn. You gain life equal to that
//! creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShelteringWord.ShelteringWordEffect", apply)];

/// Gains life equal to the targeted creature's toughness, if positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let toughness = game.power_toughness(perm).1;
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
