//! Tezzeret the Seeker: "-X: Search your library for an artifact card with mana value X or less, put it onto the
//! battlefield, then shuffle."

use super::*;
use crate::card::{Cmp, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("TezzeretTheSeeker.TezzeretTheSeekerEffect2", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cmc = cx.item.x;
    let filter = Filter(vec![
        Pred::Type { t: CardType::Artifact },
        Pred::Mv { cmp: Cmp::FewerThan, n: cmc + 1 },
    ]);
    let found = search_library(game, d, you, &filter, 1, 1, cx.source_id())?;
    if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::Battlefield) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
