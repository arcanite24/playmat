//! `CreaturesAttackingYouCount`: the number of creatures currently attacking `you` directly
//! (excluding creatures attacking planeswalkers or battles, matching Java's `CombatGroup.getDefenderId()` check).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CreaturesAttackingYouCount", creatures_attacking_you)];

fn creatures_attacking_you(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.attacking == Some(you) && o.attacking_pw.is_none()
        })
        .count() as i32
}
