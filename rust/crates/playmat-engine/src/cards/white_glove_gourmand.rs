//! White Glove Gourmand: "At the beginning of your end step, if another Human died under your control this turn,
//! create a Food token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("WhiteGloveGourmand.WhiteGloveGourmandCondition", another_human_died)];

fn another_human_died(game: &Game, you: Seat, source: ObjId) -> bool {
    let src_zcc = game.obj(source).zcc;
    game.watch.left_battlefield.iter().any(|l| {
        l.died
            && l.controller == you
            && !(l.id == source && l.zcc == src_zcc)
            && l.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Human"))
    })
}
