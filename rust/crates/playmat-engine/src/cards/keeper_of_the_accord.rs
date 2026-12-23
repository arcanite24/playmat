//! Keeper of the Accord:
//! - "At the beginning of each opponent's end step, if that player controls more creatures than you, create a 1/1 white
//!   Soldier creature token."
//! - "At the beginning of each opponent's end step, if that player controls more lands than you, you may search your
//!   library for a basic Plains card, put it onto the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("KeeperOfTheAccord.KeeperOfTheAccordCondition.CREATURES", more_creatures),
    Handler::condition("KeeperOfTheAccord.KeeperOfTheAccordCondition.LANDS", more_lands),
];

fn more_of_type(game: &Game, you: Seat, card_type: CardType) -> bool {
    let Some(active) = game.active else { return false };
    let yours = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, card_type)
        })
        .count();
    let theirs = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == active && game.has_type(id, card_type)
        })
        .count();
    yours < theirs
}

fn more_creatures(game: &Game, you: Seat, _source: ObjId) -> bool {
    more_of_type(game, you, CardType::Creature)
}

fn more_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    more_of_type(game, you, CardType::Land)
}
