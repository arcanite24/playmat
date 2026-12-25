//! Cecil, Dark Knight: "Darkness - Whenever Cecil deals damage, you lose that much life. Then if your life total is
//! less than or equal to half your starting life total, untap Cecil and transform it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("CecilDarkKnight.CecilDarkKnightCondition", low_life)];

fn low_life(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life <= game.starting_life / 2
}
