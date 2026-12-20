//! `CardsInTargetPlayersGraveyardCount`: number of cards in the target player's graveyard
//! (0-argument constructor only; filtered constructor is not matched by bare framework handler).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CardsInTargetPlayersGraveyardCount", cards_in_target_players_graveyard)];

fn cards_in_target_players_graveyard(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let target_player = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.targets.first())
        .and_then(|group| group.first())
        .and_then(|t| match t {
            Target::Player(p) => Some(*p),
            Target::Obj(_) => None,
        });
    match target_player {
        Some(p) => game.player(p).graveyard.len() as i32,
        None => 0,
    }
}
