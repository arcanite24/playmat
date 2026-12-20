//! Goblin Spymaster: "First strike. At the beginning of each opponent's end step, that player creates a 1/1 red
//! Goblin creature token with 'Creatures you control attack each combat if able.'"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GoblinSpymaster.SpyMasterGoblinCreateTokenEffect", apply).tokens(&["SpyMasterGoblinToken"])];

/// Creates a 1/1 red Goblin token under the active opponent's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    cx.run_as(game, d, &[token_effect(&cx.tokens[0], 1)], player);
    if d.stopped() {
        return None;
    }
    Some(())
}
