//! `AntManElusiveAvengerPredicate`: permanent has power greater than the source's power while source is on the battlefield.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("AntManElusiveAvengerPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    if game.obj(src).zone != Zone::Battlefield {
        return false;
    }
    game.power_toughness(id).0 > game.power_toughness(src).0
}
