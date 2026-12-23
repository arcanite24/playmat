//! Centaur Omenreader: "As long as Centaur Omenreader is tapped, creature spells you cast cost {2} less to cast."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "CentaurOmenreader.CentaurOmenreaderSpellsCostReductionEffect",
    CostKind::Reduce,
    applies,
    reduce_two,
)
.args(&["filter"])];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none()
        && of.seat == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(cx.source).tapped
        && of.face.is(CardType::Creature)
}

fn reduce_two(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}
