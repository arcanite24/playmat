//! `DealtDamageToAnOpponent`: "{this} dealt damage to an opponent this turn".
//! Reads `Game::damaged_players` (`PlayerDamagedBySourceWatcher`), matching the source's current zone-change count.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("DealtDamageToAnOpponent", dealt_damage_to_opponent)];

fn dealt_damage_to_opponent(game: &Game, you: Seat, source: ObjId) -> bool {
    let zcc = game.obj(source).zcc;
    let opps = game.opponents_of(you);
    game.damaged_players.iter().any(|&(s, z, p)| s == source && z == zcc && opps.contains(&p))
}
