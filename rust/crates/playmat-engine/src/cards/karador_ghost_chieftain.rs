//! Karador, Ghost Chieftain: "This spell costs {1} less to cast for each creature card in your graveyard. Once
//! during each of your turns, you may cast a creature spell from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "KaradorGhostChieftain.KaradorGhostChieftainCostReductionEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.in_any_zone()];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source
}

fn reduce(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = game
        .player(cx.controller)
        .graveyard
        .iter()
        .filter(|id| game.has_type(**id, CardType::Creature))
        .count() as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
