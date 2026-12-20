//! Magnus the Red: "Flying. Unearthly Power - Instant and sorcery spells you cast cost {1} less to cast for each
//! creature token you control. Blade of Magnus - Whenever Magnus the Red deals combat damage to a player, create a 3/3
//! red Spawn creature token."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("MagnusTheRed.MagnusTheRedEffect", CostKind::Reduce, applies, reduce_by_tokens)];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && of.face.types.iter().any(|t| matches!(t, CardType::Instant | CardType::Sorcery))
}

fn reduce_by_tokens(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == cx.controller && o.token && game.has_type(id, CardType::Creature)
        })
        .count() as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
