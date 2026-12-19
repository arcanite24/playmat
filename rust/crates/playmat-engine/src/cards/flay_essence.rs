//! Flay Essence: "Exile target creature or planeswalker. You gain life equal to the number of counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlayEssence.FlayEssenceEffect", apply)];

/// Counts all counters on the target permanent, exiles it, and gains that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    let life: i32 = game.obj(p).counters.iter().map(|(_, n)| (*n).max(0)).sum();
    game.move_to(p, Zone::Exile);
    gain_life(game, cx.controller(), life);
    Some(())
}
