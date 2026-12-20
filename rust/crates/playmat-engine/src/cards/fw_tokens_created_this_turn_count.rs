//! `TokensCreatedThisTurnCount`: the number of tokens `you` created this turn (`CreatedTokenWatcher`).
//! Counts entries in `TurnWatch::entered_permanents` for `you` that are tokens and did not enter from the stack
//! (matching `rules.rs`'s `CREATED_TOKEN` check, which excludes copies of permanent spells resolving).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("TokensCreatedThisTurnCount", tokens_created_this_turn)];

fn tokens_created_this_turn(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .entered_permanents
        .iter()
        .filter(|&&(id, _, controller)| {
            controller == you && {
                let o = game.obj(id);
                o.token && o.entered_from != Some(Zone::Stack)
            }
        })
        .count() as i32
}
