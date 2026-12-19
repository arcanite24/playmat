//! Drafna's Restoration: "Put any number of target artifact cards from target player's graveyard on top of their library
//! in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrafnasRestoration.DrafnasRestorationEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(1).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    put_on_library(game, d, cx.controller(), &cards, true, true).then_some(())
}
