//! Estinien Varlineau: "At the beginning of your second main phase, you draw X cards and lose X life, where X is
//! the number of your opponents who were dealt combat damage by Estinien Varlineau or a Dragon this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("EstinienVarlineau.EstinienVarlineauValue", count)];

fn was_dragon(game: &Game, id: ObjId, zcc: u32) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        return game.has_subtype(id, "Dragon");
    }
    game.watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == id && l.zcc == zcc)
        .is_some_and(|l| l.subtypes.iter().any(|s| s == "Dragon"))
}

fn count(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    let src_zcc = game.obj(source).zcc;
    let mut n = 0;
    for opp in 0..game.seats() {
        if opp == you {
            continue;
        }
        let hit = game.watch.damage.iter().any(|d| {
            d.combat
                && d.to == Target::Player(opp)
                && ((d.source == source && d.source_zcc == src_zcc) || was_dragon(game, d.source, d.source_zcc))
        });
        if hit {
            n += 1;
        }
    }
    n
}
