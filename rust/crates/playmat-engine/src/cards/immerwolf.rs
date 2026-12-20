//! Immerwolf: "Intimidate. Other Wolf and Werewolf creatures you control get +1/+1. Non-Human Werewolves you control
//! can't transform."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("Immerwolf.ImmerwolfEffect", non_human_werewolf, &[Restrict::CantTransform(always)])];

fn non_human_werewolf(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_subtype(id, "Werewolf")
        && !game.has_subtype(id, "Human")
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
