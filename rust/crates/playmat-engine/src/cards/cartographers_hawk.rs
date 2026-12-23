//! Cartographer's Hawk: "Flying. When Cartographer's Hawk deals combat damage to a player who controls more lands
//! than you, return it to its owner's hand. If you do, you may search your library for a Plains card, put it onto the
//! battlefield tapped, then shuffle."

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CartographersHawk.CartographersHawkTriggeredAbility",
        "new DealsCombatDamageToAPlayerTriggeredAbility(new CartographersHawkEffect(), false, true)",
        more_lands,
    ),
    Handler::effect("CartographersHawk.CartographersHawkEffect", apply),
];

fn lands_of(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land))
        .count()
}

fn more_lands(game: &Game, t: &StackItem) -> bool {
    let Some(Target::Player(defender)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    lands_of(game, t.controller) < lands_of(game, defender)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    game.move_to(src, Zone::Hand);
    if game.obj(src).zone != Zone::Hand {
        return Some(());
    }
    if !choose_use(game, d, you, "Search your library for Plains card?")? {
        return Some(());
    }
    let plains = Filter(vec![Pred::Subtype { s: "Plains".into() }]);
    let chosen = search_library(game, d, you, &plains, 0, 1, src)?;
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, PutCards::BattlefieldTapped) {
        return None;
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
