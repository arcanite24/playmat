//! Diviner Spirit: "Whenever Diviner Spirit deals combat damage to a player, you and that player each draw that many
//! cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DivinerSpirit.DivinerSpiritEffect", apply)];

/// both the controller and the damaged player draw cards equal to the combat damage dealt
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(damaged) = cx.player(0) else { return Some(()) };
    let amount = cx.item.x;
    if amount > 0 {
        draw(game, cx.controller(), amount as usize);
        draw(game, damaged, amount as usize);
    }
    Some(())
}
