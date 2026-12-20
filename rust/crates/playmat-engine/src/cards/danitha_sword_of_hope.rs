//! Danitha, Sword of Hope: "Whenever you cast an Equipment spell or a spell that targets a creature you control,
//! draw a card. This ability triggers only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "DanithaSwordOfHope.SpellOrTargetsPermanentPredicate",
    is_equipment_or_targets_own_creature,
)];

/// Matches a spell with the Equipment subtype or a spell on the stack targeting a creature you control.
fn is_equipment_or_targets_own_creature(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if game.has_subtype(id, "Equipment") {
        return true;
    }
    let Some(item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let stack_slots = stack_target_slots(game, item);
    item.targets
        .iter()
        .enumerate()
        .filter(|(k, _)| stack_slots.get(*k) != Some(&true))
        .flat_map(|(_, ts)| ts.iter())
        .any(|t| {
            if let Target::Obj(obj) = t {
                let o = game.obj(*obj);
                o.zone == Zone::Battlefield && o.controller == you && game.has_type(*obj, CardType::Creature)
            } else {
                false
            }
        })
}
