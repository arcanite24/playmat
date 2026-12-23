//! `CreatedTokenThisTurnCondition`: true if `you` created a token this turn (`CreatedTokenWatcher`).
//! Matches `fw_tokens_created_this_turn_count.rs`.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("CreatedTokenThisTurnCondition", created_token_this_turn)];

fn created_token_this_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.entered_permanents.iter().any(|&(id, _, controller)| {
        controller == you && {
            let o = game.obj(id);
            o.token && o.entered_from != Some(Zone::Stack)
        }
    })
}
