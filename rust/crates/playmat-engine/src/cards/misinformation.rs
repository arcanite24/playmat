//! Misinformation: "Put up to three target cards from an opponent's graveyard on top of their library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Misinformation.MisinformationEffect", apply)];

/// Puts the targeted cards still in a graveyard on top of their owner's library in an order chosen by the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if !put_on_library(game, d, you, &cards, true, true) {
        return None;
    }
    Some(())
}
