//! Hooded Horror: "Hooded Horror can't be blocked as long as defending player controls the most creatures or is tied
//! for the most."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "HoodedHorror.HoodedHorrorCantBeBlockedEffect",
    applies,
    &[Restrict::CantBeBlocked(defending_has_most)],
)];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    id == cx.source && (o.attacking.is_some() || o.attacking_pw.is_some())
}

fn defending_has_most(game: &Game, _cx: &StaticCx, _attacker: ObjId, blocker: ObjId) -> bool {
    let defender = game.obj(blocker).controller;
    let count_creatures = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == seat && game.has_type(p, CardType::Creature))
            .count()
    };
    let def_count = count_creatures(defender);
    (0..game.seats())
        .filter(|&s| !game.player(s).lost)
        .all(|s| s == defender || count_creatures(s) <= def_count)
}
