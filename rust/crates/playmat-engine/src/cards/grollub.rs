//! Grollub: "Whenever Grollub is dealt damage, each opponent gains that much life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Grollub.EachOpponentGainsLifeEffect", apply)];

/// Each opponent gains life equal to the damage dealt (`cx.item.x`, matching `getValue("damage")`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let you = cx.controller();
    for opp in game.opponents_of(you) {
        gain_life(game, opp, amount);
    }
    Some(())
}
