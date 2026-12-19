//! Ancient Silver Dragon: "Whenever Ancient Silver Dragon deals combat damage to a player, roll a d20. Draw cards
//! equal to the result. You have no maximum hand size for the rest of the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AncientSilverDragon.AncientSilverDragonEffect", apply)];

/// Roll a d20 and draw that many cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = roll_die(game, you, 20, cx.source_id());
    if amount > 0 {
        draw(game, you, amount as usize);
    }
    Some(())
}
