//! Pallimud: "As Pallimud enters, choose an opponent. Pallimud's power is equal to the number of tapped lands the
//! chosen player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Pallimud.PallimudCount", tapped_lands)];

fn tapped_lands(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let Some(chosen) = game.obj(source).chosen_player else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            !o.phased_out && o.controller == chosen && o.tapped && game.has_type(p, CardType::Land)
        })
        .count() as i32
}
