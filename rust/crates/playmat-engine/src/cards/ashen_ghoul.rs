//! Ashen Ghoul: "{B}: Return Ashen Ghoul from your graveyard to the battlefield. Activate only
//! during your upkeep and only if three or more creature cards are above Ashen Ghoul."

use super::*;
use crate::state::Step;

pub const HANDLERS: &[Handler] = &[Handler::condition("AshenGhoul.AshenGhoulCondition", cond)];

fn cond(game: &Game, you: Seat, source: ObjId) -> bool {
    if game.step != Some(Step::Upkeep) || game.active != Some(you) {
        return false;
    }
    let gy = &game.player(you).graveyard;
    let Some(pos) = gy.iter().position(|&c| c == source) else {
        return false;
    };
    gy[pos + 1..].iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() >= 3
}
