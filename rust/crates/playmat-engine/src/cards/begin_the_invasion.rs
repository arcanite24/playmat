//! Begin the Invasion: "Search your library for up to X battle cards with different names, put them onto the
//! battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BeginTheInvasion.BeginTheInvasionEffect", apply)];

/// Search library for up to X battle cards with different names, put them onto the battlefield, then shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = cx.item.x.max(0) as usize;
    if x == 0 {
        if !cant_search_library(game, you, you, src) {
            let sources = game.trigger_sources();
            let fired =
                game.triggers(sources, |_, _, p, t| matches!(t, Trigger::OpponentSearchesLibrary) && p != you);
            game.pending.extend(fired);
        }
    } else {
        let filter = crate::card::Filter::of(vec![
            crate::card::Pred::Type { t: CardType::Battle },
            crate::card::Pred::DifferentName,
        ]);
        let found = search_library(game, d, you, &filter, 0, x, src)?;
        let found: Vec<ObjId> = found.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
