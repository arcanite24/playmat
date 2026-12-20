//! Cursed Rack: "As Cursed Rack enters the battlefield, choose an opponent. The chosen player's maximum hand size is
//! four."

use super::*;

/// Matches the mark written by `ChooseOpponentEffect`.
const MARK: &str = "chosen_player:";

pub const HANDLERS: &[Handler] =
    &[Handler::rule("CursedRack.CursedRackHandSizeEffect", Rule::MaxHandSize(chosen_hand_size))];

/// Sets the chosen opponent's maximum hand size to four.
fn chosen_hand_size(game: &Game, cx: &StaticCx, seat: Seat) -> Option<usize> {
    let chosen = game
        .obj(cx.source)
        .marks
        .iter()
        .find_map(|m| m.strip_prefix(MARK)?.parse::<Seat>().ok())?;
    (seat == chosen).then_some(4)
}
