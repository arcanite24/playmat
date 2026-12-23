//! Skyshroud War Beast:
//! - "As Skyshroud War Beast enters, choose an opponent."
//! - "Skyshroud War Beast's power and toughness are each equal to the number of nonbasic lands the chosen player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SkyshroudWarBeast.SkyshroudWarBeastEffect",
    is_source,
    Layer::SetPt(set_pt),
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn set_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let Some(chosen) = game.obj(cx.source).chosen_player else {
        return (0, 0);
    };
    let n = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.phased_out
                && o.controller == chosen
                && game.has_type(p, CardType::Land)
                && !game.has_supertype(p, "BASIC")
        })
        .count() as i32;
    (n, n)
}
