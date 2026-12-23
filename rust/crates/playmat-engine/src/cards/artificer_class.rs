//! Artificer Class: "The first artifact spell you cast each turn costs {1} less to cast."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("ArtificerClass.ArtificerClassPredicate", first_artifact_spell)];

fn first_artifact_spell(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if !game.obj(id).def.is(CardType::Artifact) && !game.has_type(id, CardType::Artifact) {
        return false;
    }
    !game.watch.spells.iter().any(|s| {
        s.caster == you && (game.obj(s.card).def.is(CardType::Artifact) || game.has_type(s.card, CardType::Artifact))
    })
}
