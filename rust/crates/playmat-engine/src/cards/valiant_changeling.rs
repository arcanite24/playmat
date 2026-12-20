//! Valiant Changeling: "This spell costs {1} less to cast for each creature type among creatures you control. This
//! effect can't reduce the amount of mana this spell costs by more than {5}. Changeling. Double strike."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "ValiantChangeling.ValiantChangelingCostReductionEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.in_any_zone()];

/// Applies only when casting Valiant Changeling itself.
fn applies(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source
}

/// Reduces the generic mana cost by up to 5 based on distinct creature types among creatures the controller controls.
fn reduce(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let mut subtypes: HashSet<String> = HashSet::new();
    let mut reduction: u32 = 0;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller != cx.controller || o.phased_out || !game.has_type(id, CardType::Creature) {
            continue;
        }
        let replaced = crate::rules::cards::set_subtypes(game, id);
        if replaced.is_none() && o.def.all_creature_types && o.creature_types.is_none() {
            reduction = 5;
            break;
        }
        let base = replaced
            .unwrap_or_else(|| o.creature_types.clone().unwrap_or_else(|| o.def.subtypes.clone()));
        for s in base.iter().map(String::as_str).chain(game.added_subtypes(id)) {
            if !crate::card::NON_CREATURE_TYPES.contains(&s) {
                subtypes.insert(s.to_string());
            }
        }
        reduction = subtypes.len() as u32;
        if reduction >= 5 {
            reduction = 5;
            break;
        }
    }
    cost.generic = cost.generic.saturating_sub(reduction.min(5));
}
