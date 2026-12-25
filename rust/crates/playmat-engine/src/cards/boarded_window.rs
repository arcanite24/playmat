//! Boarded Window: "At the beginning of each end step, if you were dealt 4 or more damage this turn, exile Boarded
//! Window."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BoardedWindow.BoardedWindowCondition", dealt_four_or_more)];

/// Checks `DamageDoneWatcher`: whether `you` were dealt 4 or more total damage this turn.
fn dealt_four_or_more(game: &Game, you: Seat, _source: ObjId) -> bool {
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Player(you))
        .map(|d| d.amount)
        .sum();
    total >= 4
}
