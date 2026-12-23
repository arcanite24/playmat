//! Ethersworn Canonist: "Each player who has cast a nonartifact spell this turn can't cast additional nonartifact
//! spells."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "EtherswornCanonist.EtherswornCanonistReplacementEffect",
    Rule::CantCast(cant_cast),
)];

/// Blocks casting a nonartifact spell if that player has already cast a nonartifact spell this turn.
fn cant_cast(game: &Game, _cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    if face.is(CardType::Artifact) {
        return false;
    }
    game.watch
        .spells
        .iter()
        .any(|s| s.caster == seat && !game.obj(s.card).def.is(CardType::Artifact))
}
