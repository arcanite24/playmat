//! Premature Burial: "Destroy target nonblack creature that entered the battlefield since your last turn ended."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "PrematureBurial.PrematureBurialPredicate",
    entered_since_last_turn_ended,
)];

fn entered_since_last_turn_ended(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield {
        return false;
    }
    if game.watch.entered_permanents.iter().any(|&(p, zcc, _)| p == id && zcc == o.zcc) {
        return true;
    }
    if game.active == Some(you) {
        return game.watch.entered_last_turn.iter().any(|&(_, _, p)| p == id);
    }
    false
}
