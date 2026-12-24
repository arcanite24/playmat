//! Omnath, Locus of the Void: "Omnath gets +1/+1 for each unspent mana you have. If you would lose unspent mana,
//! that mana becomes colorless instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("OmnathLocusOfTheVoid.TotalUnspentManaCount", total_unspent_mana),
    Handler::rule(
        "OmnathLocusOfTheVoid.OmnathUnspentManaBecomesColorlessEffect",
        Rule::ManaBecomes(becomes_colorless),
    ),
];

fn total_unspent_mana(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let p = game.player(you);
    let cond: u32 = p.conditional_pool.iter().map(|(m, ..)| m.total()).sum();
    (p.mana_pool.total() + cond) as i32
}

fn becomes_colorless(_game: &Game, cx: &StaticCx, seat: Seat) -> Option<usize> {
    (seat == cx.controller).then_some(5)
}
