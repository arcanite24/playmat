//! IG-88B: "Bounty: Whenever IG-88B deals combat damage to a player, that player loses life equal to the number of
//! bounty counters on creatures they control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("IG88B.CountersOnDefendingPlayerCreaturesCount", bounty_counters)];

fn bounty_counters(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(defender)) = game
        .resolving_item
        .as_ref()
        .and_then(|i| i.targets.first()?.first())
    else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == *defender && game.has_type(id, CardType::Creature))
        .map(|&id| game.obj(id).counter("bounty"))
        .sum()
}
