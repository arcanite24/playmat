//! Caged Sun: "As Caged Sun enters, choose a color. Creatures you control of the chosen color get +1/+1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CagedSun.CagedSunEffect2",
    of_chosen_color,
    Layer::ModifyPt(plus_one),
)];

fn of_chosen_color(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(c) = super::hall_of_triumph::chosen_color(game, cx.source) else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.colors(id).contains(&c)
}

fn plus_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
