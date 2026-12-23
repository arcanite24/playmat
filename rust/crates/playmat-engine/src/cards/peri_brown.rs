//! Peri Brown: "The first historic spell you cast each turn has convoke. Doctor's companion"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "PeriBrown.PeriBrownFirstHistoricCastSpellPredicate",
    first_historic_spell,
)];

fn first_historic_spell(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let historic = game.has_type(id, CardType::Artifact)
        || game.has_supertype(id, "LEGENDARY")
        || game.has_subtype(id, "Saga");
    if !historic {
        return false;
    }
    if game.obj(id).zone == Zone::Stack {
        game.watch.spells.iter().find(|s| s.caster == you && s.historic).is_none_or(|s| s.card == id)
    } else {
        !game.watch.spells.iter().any(|s| s.caster == you && s.historic)
    }
}
