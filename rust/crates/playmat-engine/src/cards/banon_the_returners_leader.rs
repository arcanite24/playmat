//! Banon, the Returners' Leader: predicate matching creature cards in your graveyard put there from
//! anywhere other than the battlefield this turn.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("BanonTheReturnersLeader.BanonTheReturnersLeaderPredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.watch.to_graveyard.iter().any(|&(c, z, from_bf)| c == id && z == zcc && !from_bf)
}
