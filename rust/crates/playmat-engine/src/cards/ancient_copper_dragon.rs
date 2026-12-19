//! Ancient Copper Dragon: "Whenever this creature deals combat damage to a player, roll a d20. You create a number of
//! Treasure tokens equal to the result."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AncientCopperDragon.AncientCopperDragonEffect", apply).tokens(&["TreasureToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = roll_die(game, you, 20, cx.source_id());
    if crate::log::kept(game) {
        let from = format!(" (source: {})", crate::log::object(game, cx.source_id()));
        crate::log::inform(
            game,
            format!("[Roll a die] {} rolled a d20, result: {}{}", crate::log::player(you), amount, from),
        );
    }
    if amount > 0 {
        let Some(token) = cx.tokens.first() else { return Some(()) };
        cx.create_tokens(game, d, token, amount);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
