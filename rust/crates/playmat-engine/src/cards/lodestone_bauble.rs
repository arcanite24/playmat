//! Lodestone Bauble: "{1}, {T}, Sacrifice Lodestone Bauble: Put up to four target basic land cards from a player's
//! graveyard on top of their library in any order. That player draws a card at the beginning of the next turn's
//! upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LodestoneBauble.LodestoneBaubleEffect", apply)];

/// Puts up to four targeted basic land cards from the graveyard on top of their owner's library in any order chosen by
/// the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(1).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if !cards.is_empty() && !put_on_library(game, d, cx.controller(), &cards, true, true) {
        return None;
    }
    Some(())
}
