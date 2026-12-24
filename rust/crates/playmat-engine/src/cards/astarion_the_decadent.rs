//! Astarion's Feed mode uses the targeted opponent's life lost this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AstarionTheDecadent.AstarionTheDecadentValue", target_life_lost)];

fn target_life_lost(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(player)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first()?.first().copied())
    else {
        return 0;
    };
    game.player(player).life_lost
}
