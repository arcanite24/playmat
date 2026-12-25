//! Drach'Nyen: "Equipped creature has menace and gets +X/+0, where X is the exiled card's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DrachNyenValue", exiled_creature_power)];

fn exiled_creature_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let source_zcc = game.obj(source).zcc;
    game.exile
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).exiled_with == Some((source, source_zcc))
                || game.exiled_for_source.contains(&(source, source_zcc, id))
        })
        .map(|id| game.obj(id).def.power)
        .sum()
}
