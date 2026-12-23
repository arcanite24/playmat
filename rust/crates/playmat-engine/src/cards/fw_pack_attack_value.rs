//! `PackAttackValue`: number of distinct players currently being attacked.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("PackAttackValue", calc)];

fn calc(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut attacked: Vec<Seat> = Vec::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.attacking_pw.is_none() {
            if let Some(p) = o.attacking {
                if !attacked.contains(&p) {
                    attacked.push(p);
                }
            }
        }
    }
    attacked.len() as i32
}
