//! Blast-Furnace Hellkite: "Artifact offering. Flying, double strike. Creatures attacking your opponents have double
//! strike."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("BlastFurnaceHellkite.BlastFurnaceHellkitePredicate", attacking_opponent)];

fn attacking_opponent(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.attacking_pw.is_none() && o.attacking.is_some_and(|def| def != you)
}
