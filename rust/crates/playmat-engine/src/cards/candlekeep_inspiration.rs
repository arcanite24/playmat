//! Candlekeep Inspiration: the effect counts instant, sorcery, and Adventure cards in your graveyard and exile.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CandlekeepInspiration.CandlekeepInspirationValue", count_spells)];

fn count_spells(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut cards = game.player(you).graveyard.clone();
    cards.extend(game.exile.iter().copied().filter(|&id| game.obj(id).owner == you));
    cards
        .iter()
        .filter(|&&id| {
            let def = &game.obj(id).def;
            def.adventure.is_some() || def.types.contains(&CardType::Instant) || def.types.contains(&CardType::Sorcery)
        })
        .count() as i32
}
