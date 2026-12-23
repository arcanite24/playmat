//! `KrovikanHorrorCondition`: this card is in your graveyard with a creature card directly above it.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("KrovikanHorrorCondition", check)];

fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    let gy = &game.player(you).graveyard;
    let Some(pos) = gy.iter().position(|&id| id == source) else {
        return false;
    };
    gy.get(pos + 1).is_some_and(|&above| game.has_type(above, CardType::Creature))
}
