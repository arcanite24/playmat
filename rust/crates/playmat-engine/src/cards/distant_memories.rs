//! Distant Memories: "Search your library for a card, exile it, then shuffle. Any opponent may have you put that card
//! into your hand. If no player does, you draw three cards."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("DistantMemories.DistantMemoriesEffect", apply)];

/// Searches the library for a card, exiles it, shuffles, asks each opponent whether to put it into the controller's
/// hand, then puts it in hand if any agreed or draws three cards otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::default();
    let found = search_library(game, d, you, &filter, 1, 1, src)?;
    let card = found.first().copied();

    if let Some(c) = card {
        game.move_to(c, Zone::Exile);
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;

        let msg = format!(
            "Have {} put {} in their hand? If none of their opponents says yes, they will draw three cards.",
            log::player(you),
            game.obj(c).name()
        );
        let mut put_in_hand = false;
        for opp in game.opponents_of(you) {
            if game.player(opp).lost {
                continue;
            }
            if choose_use(game, d, opp, &msg)? {
                put_in_hand = true;
                log::inform(
                    game,
                    format!("{} decides to put the selected card into the player's hand.", log::player(opp)),
                );
            } else {
                log::inform(game, format!("{} decides to leave the card in exile.", log::player(opp)));
            }
        }
        if put_in_hand {
            if game.obj(c).zone == Zone::Exile {
                game.move_to(c, Zone::Hand);
            }
        } else {
            draw(game, you, 3);
        }
    } else {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }

    Some(())
}
