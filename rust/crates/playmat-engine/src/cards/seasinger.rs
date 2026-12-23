//! Seasinger: "{T}: Gain control of target creature whose controller controls an Island for as long as you control
//! Seasinger and Seasinger remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "Seasinger.SeasingerPredicate",
    controller_controls_island,
)];

fn controller_controls_island(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    game.battlefield
        .iter()
        .any(|&oid| game.obj(oid).controller == ctrl && game.has_subtype(oid, "Island"))
}
