//! Mask of the Mimic: "As an additional cost to cast this spell, sacrifice a creature. Search your library for a
//! card with the same name as target nontoken creature, put that card onto the battlefield, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("MaskOfTheMimic.MaskOfTheMimicEffect", apply)];

/// Searches the controller's library for a card with the same name as target nontoken creature, puts it onto the
/// battlefield, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(creature).name().to_string();
    let filter = Filter::of(vec![Pred::Name { n: name }]);
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, you, false);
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
