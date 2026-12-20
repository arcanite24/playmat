//! Kassandra, Eagle Bearer: "Haste. When Kassandra enters, search your graveyard, hand, and library for a card named
//! The Spear of Leonidas, put it onto the battlefield, then shuffle. Whenever a creature you control with a legendary
//! Equipment attached to it deals combat damage to a player, draw a card."

use super::*;

const SPEAR_NAME: &str = "The Spear of Leonidas";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KassandraEagleBearer.KassandraEagleBearerEffect", apply),
    Handler::predicate("KassandraEagleBearer.KassandraEagleBearerPredicate", has_legendary_equipment),
];

/// Searches the controller's library, and if not found there searches hand and graveyard (requiring a choice if one is
/// in the graveyard), puts the card onto the battlefield, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter(vec![Pred::Name { n: SPEAR_NAME.into() }]);
    let mut spear = search_library(game, d, you, &filter, 0, 1, src)?.first().copied();
    if spear.is_none() {
        let mut pool: Vec<ObjId> = game
            .player(you)
            .hand
            .iter()
            .copied()
            .filter(|&c| game.obj(c).name() == SPEAR_NAME)
            .collect();
        let in_gy: Vec<ObjId> = game
            .player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.obj(c).name() == SPEAR_NAME)
            .collect();
        let min = if in_gy.is_empty() { 0 } else { 1 };
        pool.extend(in_gy);
        if !pool.is_empty() {
            spear = choose_cards(game, d, you, &pool, &pool, min, 1, "card named The Spear of Leonidas")?
                .first()
                .copied();
        }
    }
    if let Some(card) = spear {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

/// Checks whether a permanent has a legendary Equipment attached to it.
fn has_legendary_equipment(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    game.attachments(id)
        .any(|a| game.has_subtype(a, "Equipment") && game.has_supertype(a, "LEGENDARY"))
}
