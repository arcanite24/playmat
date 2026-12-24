//! Sailors' Bane: "This spell costs {1} less to cast for each card you own in exile and in your graveyard that's an
//! instant card, a sorcery card, or a card that has an Adventure. Ward {4}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("SailorsBane.SailorsBaneValue", count_cards)];

fn matches_card(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery) || o.def.adventure.is_some()
}

/// Counts instant, sorcery, and Adventure cards you own in exile and in your graveyard.
fn count_cards(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let gy = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| matches_card(game, c))
        .count();
    let ex = game
        .exile
        .iter()
        .filter(|&&c| game.obj(c).owner == you && matches_card(game, c))
        .count();
    (gy + ex) as i32
}
