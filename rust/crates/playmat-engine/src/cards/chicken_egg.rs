//! Chicken Egg: "At the beginning of your upkeep, roll a six-sided die. If you roll a 6, sacrifice Chicken Egg and
//! create a 4/4 red Giant Bird creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ChickenEgg.ChickenEggEffect", apply).tokens(&["GiantBirdToken"])];

/// Rolls a d6; on a 6, sacrifices the source if still on the battlefield and creates a Giant Bird token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let result = roll_die(game, cx.controller(), 6, cx.source_id());
    if result == 6 {
        if cx.source_on_battlefield(game) {
            sacrifice(game, cx.source_id());
        }
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
