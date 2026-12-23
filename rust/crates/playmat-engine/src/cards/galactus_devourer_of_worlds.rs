//! Galactus, Devourer of Worlds: "Galactus attacks an opponent with the most life among your opponents each combat
//! if able unless you control a creature named Silver Surfer, Galactus's Herald."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "GalactusDevourerOfWorlds.GalactusDevourerOfWorldsEffect",
    applies,
    &[Require::MustAttack(must_attack), Require::MustAttackPlayer(must_attack_player)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_player(game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    (0..game.seats())
        .filter(|&s| s != cx.controller && !game.player(s).lost)
        .max_by_key(|&s| game.player(s).life)
}
