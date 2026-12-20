//! Diabolic Revelation: "Search your library for up to X cards, put those cards into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiabolicRevelation.DiabolicRevelationEffect", apply)];

/// Searches the controller's library for up to X cards (just shuffles if X < 1), moves them to hand, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x < 1 {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let chosen = search_library(game, d, you, &Filter(vec![]), 0, x as usize, cx.source_id())?;
    let in_lib: Vec<ObjId> = chosen.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !in_lib.is_empty() {
        put_cards(game, d, you, &in_lib, crate::card::PutCards::Hand);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
