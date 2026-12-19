//! Shaun & Rebecca, Agents: "When Shaun & Rebecca, Agents enters the battlefield, search your
//! graveyard, hand, and library for a card named The Animus and put it onto the battlefield, then
//! shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ShaunAndRebeccaAgents.ShaunAndRebeccaAgentsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter(vec![Pred::Name { n: "The Animus".to_string() }]);
    let mut found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?.first().copied();
    if found.is_none() {
        let hand: Vec<ObjId> =
            game.player(you).hand.iter().copied().filter(|c| game.obj(*c).name() == "The Animus").collect();
        let gy: Vec<ObjId> =
            game.player(you).graveyard.iter().copied().filter(|c| game.obj(*c).name() == "The Animus").collect();
        let min = usize::from(!gy.is_empty());
        let mut pool = hand;
        pool.extend(gy);
        if !pool.is_empty() {
            found = choose_cards(game, d, you, &pool, &pool, min, 1, "")?.first().copied();
        }
    }
    if let Some(card) = found {
        enter_battlefield(game, d, card, you, false);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
