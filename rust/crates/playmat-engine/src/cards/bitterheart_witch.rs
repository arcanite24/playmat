//! Bitterheart Witch: "When this creature dies, you may search your library for a Curse card, put it onto the
//! battlefield attached to target player, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("BitterheartWitch.BitterheartWitchEffect", apply)];

/// Searches the controller's library for a Curse card, puts it onto the battlefield attached to target player, then
/// shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    if game.player(target_player).lost {
        return Some(());
    }
    let filter = Filter(vec![Pred::Subtype { s: "Curse".to_string() }]);
    let chosen = search_library(game, d, controller, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            // Suppress enter_battlefield_now's Aura enchant prompt by setting an unmatchable attach_entering zcc,
            // then attach directly to the target player once the Curse is on the battlefield.
            let skip_zcc = game.obj(card).zcc.wrapping_add(2);
            game.attach_entering = Some((card, card, skip_zcc));
            put_onto_battlefield(game, d, card, controller);
            if game.attach_entering.is_some_and(|(a, _, _)| a == card) {
                game.attach_entering = None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                game.attach_to_player(card, target_player);
            }
        }
    }
    let mut library = game.player(controller).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(controller).library = library;
    Some(())
}
