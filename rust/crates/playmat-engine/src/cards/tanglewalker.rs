//! Tanglewalker: "Each creature you control can't be blocked as long as defending player controls an artifact land."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("Tanglewalker.TanglewalkerPredicate", defender_has_artifact_land)];

fn defender_has_artifact_land(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(defender) = game.obj(id).attacking else { return false };
    game.battlefield.iter().any(|&o| {
        let ob = game.obj(o);
        ob.controller == defender
            && !ob.phased_out
            && game.has_type(o, CardType::Artifact)
            && game.has_type(o, CardType::Land)
    })
}
