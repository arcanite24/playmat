//! Ashad, the Lone Cyberman: "The first nonlegendary artifact spell you cast each turn has casualty 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "AshadTheLoneCyberman.AshadTheLoneCybermanSpellPredicate",
    is_first_nonlegendary_artifact,
)];

fn is_first_nonlegendary_artifact(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let def = &game.obj(id).def;
    if !def.is(CardType::Artifact) || def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("Legendary")) {
        return false;
    }
    !game.watch.spells.iter().any(|seen| {
        seen.caster == you
            && game.obj(seen.card).def.is(CardType::Artifact)
            && !game.obj(seen.card).def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("Legendary"))
    })
}
