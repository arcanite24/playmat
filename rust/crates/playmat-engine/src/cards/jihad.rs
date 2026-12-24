//! Jihad: "As Jihad enters, choose a color and an opponent. White creatures get +2/+1 as long as the chosen player
//! controls a nontoken permanent of the chosen color. When the chosen player controls no nontoken permanents of the
//! chosen color, sacrifice Jihad."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("Jihad.JihadOpponentCondition", opponent_controls_chosen),
    Handler::trigger("Jihad.JihadTriggeredAbility", "StateTriggeredAbility", no_chosen_permanents)
        .effects(&["new SacrificeSourceEffect()"]),
];

fn has_nontoken_of_chosen_color(game: &Game, source: ObjId) -> Option<bool> {
    let chosen_player = game.obj(source).chosen_player?;
    let color = super::hall_of_triumph::chosen_color(game, source)?;
    let any = game.battlefield.iter().any(|&p| {
        let o = game.obj(p);
        !o.phased_out && o.controller == chosen_player && !o.token && game.colors(p).contains(&color)
    });
    Some(any)
}

fn opponent_controls_chosen(game: &Game, _you: Seat, source: ObjId) -> bool {
    has_nontoken_of_chosen_color(game, source).unwrap_or(false)
}

fn no_chosen_permanents(game: &Game, t: &StackItem) -> bool {
    has_nontoken_of_chosen_color(game, t.card).is_some_and(|any| !any)
}
