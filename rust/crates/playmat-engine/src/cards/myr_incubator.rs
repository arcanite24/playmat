//! Myr Incubator: "{6}, {T}, Sacrifice Myr Incubator: Search your library for any number of artifact cards, exile
//! them, then create that many 1/1 colorless Myr artifact creature tokens. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyrIncubator.MyrIncubatorEffect", apply)
    .filters(&["new FilterArtifactCard()"])
    .tokens(&["MyrToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let chosen = search_library(game, d, you, &cx.filters[0], 0, usize::MAX, cx.source_id())?;
    let mut exiled = 0i32;
    for card in chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
            exiled += 1;
        }
    }
    if exiled > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], exiled);
        if d.stopped() {
            return None;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
