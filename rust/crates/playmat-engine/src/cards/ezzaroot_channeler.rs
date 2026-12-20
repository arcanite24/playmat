//! Ezzaroot Channeler: "Reach. Creature spells you cast cost {X} less to cast, where X is the amount of life you
//! gained this turn. {T}: You gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("EzzarootChanneler.EzzarootChannelerEffect", CostKind::Reduce, applies, reduce)];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.seat == cx.controller && of.face.is(CardType::Creature)
}

fn reduce(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let gained = game.player(cx.controller).life_gained.max(0) as u32;
    cost.generic = cost.generic.saturating_sub(gained);
}
