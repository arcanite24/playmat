//! Curse of Misfortunes: "At the beginning of your upkeep, you may search your library for a Curse card that doesn't
//! have the same name as a Curse attached to enchanted player, put it onto the battlefield attached to that player,
//! then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfMisfortunes.CurseOfMisfortunesEffect", apply)];

/// Searches the controller's library for a Curse card not sharing a name with any Curse attached to the enchanted
/// player, puts it onto the battlefield attached to that player, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target_player) = game.attached_player(src) else { return Some(()) };
    let mut preds = vec![Pred::Subtype { s: "Curse".into() }];
    for p in game.battlefield.iter().copied() {
        if game.attached_player(p) == Some(target_player) && game.has_subtype(p, "Curse") {
            preds.push(Pred::Not { x: Box::new(Pred::Name { n: game.obj(p).name().to_string() }) });
        }
    }
    let filter = Filter::of(preds);
    let found = search_library(game, d, you, &filter, 0, 1, src)?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                game.attach_to_player(card, target_player);
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
