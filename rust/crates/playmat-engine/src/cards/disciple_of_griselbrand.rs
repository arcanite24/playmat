//! Disciple of Griselbrand: "{1}, Sacrifice a creature: You gain life equal to the sacrificed creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiscipleOfGriselbrand.DiscipleOfGriselbrandEffect", apply)];

/// Gains life equal to the toughness of the creature sacrificed to pay the ability's cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let amount = cx.item.sacrificed_stats[1];
    if amount > 0 {
        gain_life(game, cx.controller(), amount);
    }
    Some(())
}
