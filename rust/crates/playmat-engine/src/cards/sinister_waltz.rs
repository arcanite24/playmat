//! Sinister Waltz: "Choose three target creature cards in your graveyard. Return two of them at random to the
//! battlefield and put the other on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SinisterWaltz.SinisterWaltzEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    let bottom = if cards.len() > 2 {
        let idx = game.rng.next_int_bound(cards.len() as i32) as usize;
        Some(cards.remove(idx))
    } else {
        None
    };
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, c, you);
        }
    }
    if let Some(b) = bottom {
        if game.obj(b).zone == Zone::Graveyard {
            to_library(game, b, false);
        }
    }
    Some(())
}
