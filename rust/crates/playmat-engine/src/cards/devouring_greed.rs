//! Devouring Greed: "As an additional cost to cast this spell, you may sacrifice any number of Spirits. Target
//! player loses 2 life plus 2 life for each Spirit sacrificed this way. You gain that much life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DevouringGreed.DevouringGreedEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let amount = 2 + (cx.item.sacrificed.len() as i32 * 2);
    lose_life(game, target, amount);
    gain_life(game, you, amount);
    Some(())
}
