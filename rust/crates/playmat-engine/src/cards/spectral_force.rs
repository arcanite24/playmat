//! Spectral Force: "Trample. Whenever Spectral Force attacks, if defending player controls no black permanents, it
//! doesn't untap during your next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SpectralForce.SpectralForceTriggeredAbility",
    "new AttacksTriggeredAbility(new DontUntapInControllersNextUntapStepSourceEffect(), false)",
    defending_player_no_black_permanents,
)];

/// Intervening "if defending player controls no black permanents" (checked on trigger and on resolution).
fn defending_player_no_black_permanents(game: &Game, t: &StackItem) -> bool {
    let Some(defender) = game.obj(t.card).attacking else {
        return false;
    };
    !game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == defender && game.colors(id).contains(&crate::card::Color::B)
    })
}
