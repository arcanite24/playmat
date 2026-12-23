//! `ArrowVolleyTrapCondition`: four or more creatures are attacking.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ArrowVolleyTrapCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.attacking.is_some() || o.attacking_pw.is_some()
        })
        .count()
        > 3
}
