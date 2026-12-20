//! Victory of the Pyrohammer: "I: Victory of the Pyrohammer deals 4 damage to each creature and each planeswalker.
//! Victory of the Pyrohammer gains 'Damage isn't removed from creatures during cleanup steps.' II, III: Victory of the
//! Pyrohammer deals 1 damage to each creature and each planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "VictoryOfThePyrohammer.VictoryOfThePyrohammerDamageEffect",
    Rule::KeepsDamage(is_creature),
)];

/// `REMOVE_DAMAGE_EOT` of a creature on the battlefield
fn is_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Creature)
}
