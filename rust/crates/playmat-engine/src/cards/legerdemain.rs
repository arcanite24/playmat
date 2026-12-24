//! Legerdemain: "Exchange control of target artifact or creature and another target permanent that shares one of
//! those types with it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("Legerdemain.SharesTypePredicate", shares_artifact_or_creature)];

fn shares_artifact_or_creature(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let first = game
        .chosen_before
        .first()
        .and_then(|t| if let Target::Obj(o) = *t { Some(o) } else { None })
        .or_else(|| {
            let src = source?;
            game.stack
                .iter()
                .rev()
                .find(|it| it.card == src && it.ability.is_none())
                .and_then(|it| it.targets.first())
                .and_then(|g| g.first())
                .and_then(|t| if let Target::Obj(o) = *t { Some(*o) } else { None })
        });
    let Some(first) = first else {
        return true;
    };
    (game.has_type(first, CardType::Creature) && game.has_type(id, CardType::Creature))
        || (game.has_type(first, CardType::Artifact) && game.has_type(id, CardType::Artifact))
}
