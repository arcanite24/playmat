//! Noble Benefactor: "When Noble Benefactor dies, each player may search their library for a card and put that card
//! into their hand. Then each player who searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NobleBenefactor.NobleBenefactorEffect", apply)];

/// Each player in turn order starting with the controller may search their library for a card, put it into their hand,
/// and shuffle if they chose to search.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).collect();
    let any = Filter(Vec::new());
    for p in seats {
        if choose_use(game, d, p, "Search your library for a card to put into your hand?")? {
            let found = search_library(game, d, p, &any, 1, 1, cx.source_id())?;
            for c in found {
                if game.obj(c).zone == Zone::Library {
                    game.move_to(c, Zone::Hand);
                }
            }
            let mut library = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    Some(())
}
