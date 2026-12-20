//! `SpellsCostReductionAllOfChosenSubtypeEffect(filter, amount[, onlyControlled])`: spells matching `filter`
//! that have the subtype chosen for the source permanent cost `amount` generic mana less to cast
//! (Urza's Incubator, Herald's Horn).

use super::*;
use crate::card::{Filter, ManaCost, Pred};

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "SpellsCostReductionAllOfChosenSubtypeEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.args(&["filter", "int", "bool"])];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() {
        return false;
    }
    if cx.arg_bool(2) && of.seat != cx.controller {
        return false;
    }
    let Some(chosen) = game.obj(cx.source).chosen_type.as_ref() else {
        return false;
    };
    let Some(filter) = cx.filters.first() else {
        return false;
    };
    let same_def = std::ptr::eq(of.face, &*game.obj(of.card).def);
    let matches_filter = if same_def {
        game.filter_matches(filter, cx.controller, Some(cx.source), of.card)
    } else {
        filter.0.iter().all(|p| match p {
            Pred::Type { t } => of.face.is(*t),
            Pred::Subtype { s } => of.face.all_creature_types || of.face.has_subtype(s),
            Pred::Supertype { s } => of.face.supertypes.iter().any(|x| x == s),
            _ => game.filter_matches(&Filter(vec![p.clone()]), cx.controller, Some(cx.source), of.card),
        })
    };
    if !matches_filter {
        return false;
    }
    if same_def {
        game.has_subtype(of.card, chosen)
    } else {
        of.face.all_creature_types || of.face.has_subtype(chosen)
    }
}

fn reduce(_: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = cx.arg_int(1).unwrap_or(0).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
