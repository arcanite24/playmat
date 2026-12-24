//! Creature Bond: "When enchanted creature dies, Creature Bond deals damage equal to that creature's toughness to
//! the creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CreatureBond.CreatureBondValue", died_creature_toughness)];

fn died_creature_toughness(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let died = game.resolving_item.as_ref().and_then(|item| item.died.map(|(creature, _)| creature));
    let attached = game
        .obj(source)
        .attached_to
        .map(|(creature, _)| creature)
        .or_else(|| game.obj(source).lki_attached_to.map(|(creature, _)| creature));
    died.or(attached)
        .map_or(0, |creature| game.obj(creature).toughness_lki.unwrap_or_else(|| game.power_toughness(creature).1))
}
