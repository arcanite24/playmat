//! Kitesail Skirmisher: "Whenever Kitesail Skirmisher attacks, another target creature attacking the same player or
//! planeswalker gains flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "KitesailSkirmisher.KitesailSkirmisherPredicate",
    same_defender,
)];

fn same_defender(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let s = game.obj(src);
    let o = game.obj(id);
    if s.attacking_pw.is_some() || o.attacking_pw.is_some() {
        return s.attacking_pw.is_some() && s.attacking_pw == o.attacking_pw;
    }
    s.attacking.is_some() && s.attacking == o.attacking
}
