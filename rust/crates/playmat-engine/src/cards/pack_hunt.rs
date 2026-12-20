//! Pack Hunt: "Search your library for up to three cards with the same name as target creature, reveal them, put them
//! into your hand, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("PackHunt.PackHuntEffect", apply)];

/// Searches the controller's library for up to three permanent cards with the same name as the targeted creature,
/// reveals them, puts them into hand, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    let filter = Filter::of(vec![Pred::PermanentCard, Pred::Name { n: name }]);
    let (src, zcc) = cx.source;
    let found = search_library(game, d, you, &filter, 0, 3, src)?;
    if !found.is_empty() {
        let cards: Vec<(ObjId, Zone)> = found.iter().copied().map(|c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards,
        });
        for c in found {
            game.move_to(c, Zone::Hand);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
