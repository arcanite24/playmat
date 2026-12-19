//! Bucknard's Everfull Purse: "{1}, {T}: Roll a d4 and create a number of Treasure tokens equal to the result.
//! The player to your right gains control of Bucknard's Everfull Purse."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BucknardsEverfullPurse.BucknardsEverfullPurseEffect", apply).tokens(&["TreasureToken"]),
];

/// Rolls a d4 and creates that many Treasure tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 4, cx.source_id());
    if result > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, result);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
