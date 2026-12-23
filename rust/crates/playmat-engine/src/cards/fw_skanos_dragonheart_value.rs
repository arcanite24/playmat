//! `SkanosDragonheartValue`: greatest power among other Dragons you control and Dragon cards in
//! your graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("SkanosDragonheartValue", calc)];

fn calc(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    let bf_max = game
        .battlefield
        .iter()
        .filter(|&&id| {
            id != source && game.obj(id).controller == you && game.has_subtype(id, "Dragon")
        })
        .map(|&id| game.power_toughness(id).0);
    let gy_max = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&id| game.has_subtype(id, "Dragon"))
        .map(|&id| game.obj(id).def.power.unwrap_or(0));
    bf_max.chain(gy_max).max().unwrap_or(0)
}
