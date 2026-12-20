//! Insidious Dreams: "As an additional cost to cast this spell, discard X cards. Search your library for X cards. Then
//! shuffle and put those cards on top in any order."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("InsidiousDreams.InsidiousDreamsEffect", apply)];

/// Searches the controller's library for X cards, shuffles the library, then puts the chosen cards on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let min = game.player(you).library.len().min(x);
    let chosen = search_library(game, d, you, &Filter::default(), min, x, cx.source_id())?;
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if !put_on_library(game, d, you, &chosen, true, true) {
        return None;
    }
    Some(())
}
