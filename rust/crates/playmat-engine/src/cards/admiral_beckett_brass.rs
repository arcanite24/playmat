//! Admiral Beckett Brass: "At the beginning of your end step, gain control of target nonland permanent controlled by a
//! player who was dealt combat damage by three or more Pirates this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "AdmiralBeckettBrass.ControllerDealtDamageByPiratesPredicate",
    damaged_by_three_pirates,
)];

/// `DamagedByPiratesWatcher`: true when the permanent's controller was dealt combat damage by three or more distinct
/// Pirates this turn (`Game::combat_damaged_players`).
fn damaged_by_three_pirates(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    let mut pirates = Vec::new();
    for &(src, seat) in &game.combat_damaged_players {
        if seat == ctrl && !pirates.contains(&src) && game.has_subtype(src, "Pirate") {
            pirates.push(src);
        }
    }
    pirates.len() >= 3
}
