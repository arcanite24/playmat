//! Ambitious Dragonborn uses the greatest creature power among your battlefield and graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AmbitiousDragonbornValue", greatest_creature_power)];

fn greatest_creature_power(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let battlefield = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_type(*id, crate::card::CardType::Creature))
        .map(|id| game.power_toughness(id).0);
    let graveyard = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|id| game.has_type(*id, crate::card::CardType::Creature))
        .map(|id| game.obj(id).def.power);
    battlefield.chain(graveyard).max().unwrap_or(0)
}
