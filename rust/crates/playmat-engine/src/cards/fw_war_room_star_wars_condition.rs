//! `WarRoomStarWarsCondition`: it is your turn and a creature you control attacked this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("WarRoomStarWarsCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    if game.active != Some(you) {
        return false;
    }
    game.watch.attacked_players.iter().any(|&(a, az, _)| {
        let obj = game.obj(a);
        obj.zone == Zone::Battlefield && obj.zcc == az && obj.controller == you
    })
}
