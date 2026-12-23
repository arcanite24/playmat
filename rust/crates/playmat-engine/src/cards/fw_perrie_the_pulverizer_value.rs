//! `PerrieThePulverizerValue`: number of different kinds of counters among permanents you control.

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::value("PerrieThePulverizerValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut kinds: HashSet<&str> = HashSet::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == you {
            for (name, count) in &o.counters {
                if *count > 0 {
                    kinds.insert(name.as_str());
                }
            }
        }
    }
    kinds.len() as i32
}
