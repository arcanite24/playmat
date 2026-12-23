//! `DaxosSpiritSetPTEffect` (`DaxosSpiritToken`, Daxos the Returned):
//! "This creature's power and toughness are each equal to the number of experience counters you have."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("DaxosSpiritSetPTEffect", is_source, Layer::SetPt(experience_pt))];

fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn experience_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let n = game.player(cx.controller).counters.iter().filter(|(k, _)| k == "experience").map(|(_, n)| *n).sum();
    (n, n)
}
