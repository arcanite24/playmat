//! Velukan Dragon: "Flying. Whenever Velukan Dragon attacks or blocks, roll a six-sided die. Velukan Dragon gets
//! +X/+0 until end of turn, where X is the result minus 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VelukanDragon.VelukanDragonEffect", apply)];

/// Rolls a d6 and boosts Velukan Dragon by +(roll - 1)/+0 until end of turn if the result is greater than 1.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let roll = roll_die(game, cx.controller(), 6, cx.source_id());
    if roll > 1 && cx.source_on_battlefield(game) {
        boost(game, cx.source_id(), roll - 1, 0, Duration::EndOfTurn);
    }
    Some(())
}
