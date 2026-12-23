//! Y'shtola, Night's Blessed: "Vigilance. At the beginning of each end step, if a player lost 4 or more life this
//! turn, you draw a card. Whenever you cast a noncreature spell with mana value 3 or greater, Y'shtola deals 2
//! damage to each opponent and you gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("YshtolaNightsBlessed.YshtolaNightsBlessedCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|s| game.player(s).life_lost >= 4)
}
