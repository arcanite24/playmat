//! Bhaal, Lord of Murder: "As long as your life total is less than or equal to half your starting life total, Bhaal,
//! Lord of Murder has indestructible."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BhaalLordOfMurder.BhaalLordOfMurderCondition", holds)];

fn holds(game: &Game, you: Seat, _source: ObjId) -> bool {
    2 * game.player(you).life <= game.starting_life
}
