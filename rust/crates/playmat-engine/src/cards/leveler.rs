//! Leveler: "When this creature enters, exile all cards from your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Leveler.LevelerExileLibraryEffect", apply)];

/// Exiles every card currently in its controller's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.clone();
    for card in cards {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
