//! Electrostatic Bolt: "Electrostatic Bolt deals 2 damage to target creature. If that creature is an artifact
//! creature, Electrostatic Bolt deals 4 damage to it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ElectrostaticBolt.ElectrostaticBoltDamageValue", damage)];

fn damage(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let target = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.targets.first())
        .and_then(|targets| targets.first())
        .and_then(|target| match target {
            Target::Obj(id) => Some(*id),
            Target::Player(_) => None,
        });
    target.map_or(
        0,
        |id| {
            if game.has_type(id, CardType::Artifact) && game.has_type(id, CardType::Creature) {
                4
            } else {
                2
            }
        },
    )
}
