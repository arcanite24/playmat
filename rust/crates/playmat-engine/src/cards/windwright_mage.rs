//! Windwright Mage: "Lifelink. Windwright Mage has flying as long as an artifact card is in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("WindwrightMage.WindwrightMageCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).graveyard.iter().any(|&c| game.obj(c).def.is(CardType::Artifact))
}
