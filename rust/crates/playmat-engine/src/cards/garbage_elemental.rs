//! Garbage Elemental: "When Garbage Elemental enters, roll two six-sided dice. Create a number of 1/1 red Goblin
//! creature tokens equal to the difference between those results."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GarbageElementalC.GarbageElementalCEffect", apply).tokens(&["GoblinToken"])];

/// Rolls two d6 and creates a number of 1/1 red Goblin tokens equal to the absolute difference between the results.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let r1 = roll_die(game, you, 6, src);
    let r2 = roll_die(game, you, 6, src);
    let diff = (r1 - r2).abs();
    if diff > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, diff);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
