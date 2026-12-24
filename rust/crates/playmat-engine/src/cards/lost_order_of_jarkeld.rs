//! Lost Order of Jarkeld: "As Lost Order of Jarkeld enters, choose an opponent. Lost Order of Jarkeld's power and
//! toughness are each equal to 1 plus the number of creatures the chosen player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "LostOrderOfJarkeld.CreaturesControlledByChosenPlayer",
    creatures_by_chosen,
)];

/// Counts creatures controlled by the opponent chosen as this creature entered the battlefield (0 if none chosen).
fn creatures_by_chosen(game: &Game, _you: Seat, source: ObjId, _: i32) -> i32 {
    let Some(chosen) = game.obj(source).chosen_player else {
        return 0;
    };
    game.battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.phased_out && o.controller == chosen && game.has_type(p, CardType::Creature)
        })
        .count() as i32
}
