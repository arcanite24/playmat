//! Blazing Effigy: "When Blazing Effigy dies, it deals X damage to target creature, where X is 3 plus the amount of
//! damage dealt to Blazing Effigy this turn by other sources named Blazing Effigy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("BlazingEffigy.BlazingEffigyCount", value)];

fn value(game: &Game, _you: Seat, src: ObjId, _x: i32) -> i32 {
    let src_zcc = game.obj(src).zcc.saturating_sub(1);
    let extra: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| {
            d.to == Target::Obj(src)
                && d.to_zcc == src_zcc
                && d.source != src
                && game.obj(d.source).def.name.eq_ignore_ascii_case("Blazing Effigy")
        })
        .map(|d| d.amount)
        .sum();
    3i32.saturating_add(extra)
}
