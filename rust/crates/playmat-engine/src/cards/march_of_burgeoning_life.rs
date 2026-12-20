//! March of Burgeoning Life: "Choose target creature with mana value less than X. Search your library for a
//! creature card with the same name as that creature, put it onto the battlefield tapped, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("MarchOfBurgeoningLife.MarchOfBurgeoningLifeEffect", apply)];

/// Searches the controller's library for up to one creature card sharing a name with target creature, puts it onto
/// the battlefield tapped, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(perm).name().to_string();
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Name { n: name }]);
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, you, false);
            if game.obj(card).zone == Zone::Battlefield {
                game.obj_mut(card).tapped = true;
            }
            if d.stopped() {
                return None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
