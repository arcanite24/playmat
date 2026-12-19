//! Sporocyst: "Ravenous. Defender. Spore Chimney - When Sporocyst enters, search your library for up to X basic
//! land cards, put them onto the battlefield tapped, then shuffle."

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("Sporocyst.SporocystEffect", apply)];

/// Searches your library for up to X basic land cards, puts them onto the battlefield tapped, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let filter = Filter(vec![Pred::Supertype { s: "BASIC".into() }, Pred::Type { t: CardType::Land }]);
    let chosen = search_library(game, d, you, &filter, 0, x, cx.source_id())?;
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, PutCards::BattlefieldTapped) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
