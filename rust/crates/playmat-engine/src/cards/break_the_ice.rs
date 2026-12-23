//! Break the Ice: "Destroy target land that is snow or could produce {C}. Overload {4}{B}{B}."
//! (`BreakTheIcePredicate`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "BreakTheIce.BreakTheIcePredicate",
    snow_or_colorless_mana,
)];

fn snow_or_colorless_mana(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if game.has_supertype(id, "SNOW") || o.def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("SNOW")) {
        return true;
    }
    o.def.abilities.iter().any(|a| {
        matches!(
            a,
            AbilityDef::ColorlessManaAbility { .. }
                | AbilityDef::ConditionalManaAbility { colorless: true, .. }
                | AbilityDef::AnyColorManaAbility { .. }
        )
    })
}
