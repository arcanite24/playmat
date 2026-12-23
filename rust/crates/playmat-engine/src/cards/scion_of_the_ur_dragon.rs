//! Scion of the Ur-Dragon: "{2}: Search your library for a Dragon permanent card and put it into your graveyard.
//! If you do, Scion of the Ur-Dragon becomes a copy of that card until end of turn. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ScionOfTheUrDragon.ScionOfTheUrDragonEffect", apply).filters(&["filter"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let found = search_library(game, d, you, filter, 0, 1, src)?;
    if let Some(&card) = found.first() {
        let copy = game.obj(card).def.clone();
        game.move_to(card, Zone::Graveyard);
        if cx.source_on_battlefield(game) {
            become_copy_until_end_of_turn(game, src, copy);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
