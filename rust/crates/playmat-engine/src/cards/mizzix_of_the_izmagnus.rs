//! Mizzix of the Izmagnus: "Whenever you cast an instant or sorcery spell with mana value greater than the number of
//! experience counters you have, you get an experience counter. Instant and sorcery spells you cast cost {1} less to
//! cast for each experience counter you have."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("MizzixOfTheIzmagnus.MizzixOfTheIzmagnusPredicate", mv_gt_experience),
    Handler::cost(
        "MizzixOfTheIzmagnus.MizzixOfTheIzmagnusCostReductionEffect",
        CostKind::Reduce,
        is_your_instant_or_sorcery,
        reduce_by_experience,
    ),
];

fn experience(game: &Game, seat: Seat) -> i32 {
    game.player(seat).counters.iter().filter(|(k, _)| k == "experience").map(|(_, n)| *n).sum()
}

/// Predicate for the cast trigger: the spell on the stack has mana value strictly greater than its controller's
/// experience counters.
fn mv_gt_experience(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(spell) = game.stack.iter().rev().find(|i| i.card == id && i.ability.is_none()) else {
        return false;
    };
    let def = &game.obj(id).def;
    let mv = def.mana_value() as i32 + (def.cost.x as i32) * spell.x.max(0);
    mv > experience(game, spell.controller)
}

fn is_your_instant_or_sorcery(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && of.face.types.iter().any(|t| matches!(t, CardType::Instant | CardType::Sorcery))
}

fn reduce_by_experience(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = experience(game, cx.controller).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
