//! Barishi: "When Barishi dies, exile Barishi, then shuffle all creature cards from your graveyard into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Barishi.BarishiEffect", apply)];

/// Exiles this card from the graveyard if it is still there, then shuffles all creature cards from the controller's
/// graveyard into their library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    if !o.token && o.zone == Zone::Graveyard && (o.zcc == cx.source.1 || o.zcc == cx.source.1 + 1) {
        game.move_to(src, Zone::Exile);
    }
    let you = cx.controller();
    let creatures: Vec<ObjId> =
        game.player(you).graveyard.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    for c in creatures {
        to_library(game, c, true);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
