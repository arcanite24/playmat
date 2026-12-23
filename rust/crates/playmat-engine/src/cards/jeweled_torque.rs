//! Jeweled Torque: "As Jeweled Torque enters, choose a color. Whenever a player casts a spell of the chosen color,
//! you may pay {2}. If you do, you gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("JeweledTorque.JeweledTorquePredicate", of_chosen_color)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

fn of_chosen_color(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(source) = source else { return false };
    let Some((_, line)) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color") else {
        return false;
    };
    let Some(k) = NAMES.iter().position(|n| line.contains(&format!("Chosen color: {n}"))) else {
        return false;
    };
    game.colors(id).contains(&Color::ALL[k])
}
