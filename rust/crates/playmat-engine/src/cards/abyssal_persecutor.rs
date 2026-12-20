//! Abyssal Persecutor: "Flying, trample. You can't win the game and your opponents can't lose the game."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("AbyssalPersecutor.AbyssalPersecutorCannotWinEffect", Rule::CantLoseOrWin(cant_lose_or_win))];

/// `WINS` for the source's controller, `LOSES` for an opponent of theirs
fn cant_lose_or_win(_: &Game, cx: &StaticCx, seat: Seat, wins: bool) -> bool {
    (seat == cx.controller) == wins
}
