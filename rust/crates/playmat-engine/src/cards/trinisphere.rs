//! Trinisphere: "As long as Trinisphere is untapped, each spell that would cost less than three mana to cast costs
//! three mana to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "Trinisphere.TrinisphereEffect",
    CostKind::Set,
    applies,
    apply,
)];

fn applies(game: &Game, cx: &StaticCx, cost_cx: &CostCx) -> bool {
    cost_cx.ability.is_none()
        && game.obj(cx.source).zone == Zone::Battlefield
        && !game.obj(cx.source).tapped
}

fn apply(_game: &Game, _cx: &StaticCx, _cost_cx: &CostCx, cost: &mut ManaCost) {
    if cost.unpayable {
        return;
    }
    let mv = cost.mana_value();
    if mv < 3 {
        cost.generic += 3 - mv;
    }
}
