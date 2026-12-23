//! Nether Spirit: "At the beginning of your upkeep, if Nether Spirit is the only creature card in your graveyard,
//! you may return Nether Spirit to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("NetherSpirit.NetherSpiritCondition", holds)];

fn holds(game: &Game, you: Seat, source: ObjId) -> bool {
    let gy = &game.player(you).graveyard;
    gy.contains(&source) && gy.iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() == 1
}
