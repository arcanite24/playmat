//! Magewright's Stone: "{1}, {T}: Untap target creature that has an activated ability with {T} in its cost."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "MagewrightsStone.HasAbilityWithTapSymbolPredicate",
    has_tap_activated_ability,
)];

/// True when the permanent has an activated ability (including mana abilities) with `{T}` in its cost.
fn has_tap_activated_ability(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    let lost_at = game.abilities_lost_at(id);
    let has_printed = !(o.lost_all != 0 && o.zone == Zone::Battlefield)
        && lost_at.is_none()
        && o.def.abilities.iter().any(ability_has_tap);
    if has_printed {
        return true;
    }
    game.granted_abilities(id).iter().any(ability_has_tap)
}

fn ability_has_tap(ab: &AbilityDef) -> bool {
    if let Some((_, _, _, cost, _)) = ab.activated() {
        if cost.iter().any(|c| matches!(c, CostDef::TapSourceCost)) {
            return true;
        }
    }
    if ab.mana().is_some() && ab.taps_source() {
        return true;
    }
    false
}
