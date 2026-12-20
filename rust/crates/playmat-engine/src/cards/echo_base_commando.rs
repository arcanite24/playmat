//! Echo Base Commando: "Protection from Beasts. Activated abilities of creatures your opponents control cost {2} more
//! to activate."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("EchoBaseCommando.EchoBaseCommandoEffect", CostKind::Increase, applies, two_more)];

/// Activated abilities of creatures your opponents control
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some()
        && game.obj(of.card).zone == Zone::Battlefield
        && game.has_type(of.card, CardType::Creature)
        && cx.opponent(game.obj(of.card).controller)
}

/// Cost {2} more to activate
fn two_more(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}
