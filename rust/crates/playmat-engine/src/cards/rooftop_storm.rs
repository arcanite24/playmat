//! Rooftop Storm: "You may pay {0} rather than pay the mana cost for Zombie creature spells you
//! cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "RooftopStorm.RooftopStormRuleEffect",
    CostKind::Set,
    applies,
    zero_mana,
)];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_none()
        && of.seat == cx.controller
        && of.face.is(CardType::Creature)
        && (of.face.all_creature_types || of.face.has_subtype("Zombie"))
}

fn zero_mana(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    *cost = ManaCost::default();
}
