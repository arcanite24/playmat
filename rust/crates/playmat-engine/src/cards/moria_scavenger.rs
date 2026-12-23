//! Moria Scavenger: "{T}, Discard a card: Draw a card. If the discarded card was a creature card,
//! amass Orcs 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MoriaScavenger.MoriaScavengerCondition", cond)];

fn cond(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.resolving_item
        .as_ref()
        .is_some_and(|i| i.cost_discarded.iter().any(|&c| game.has_type(c, CardType::Creature)))
}
