//! Foresight: "Search your library for three cards, exile them, then shuffle. Draw a card at the beginning of the
//! next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Foresight.ForesightEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let found = search_library(game, d, you, &Filter::default(), 3, 3, cx.source_id())?;
    for c in found {
        game.move_to(c, Zone::Exile);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
