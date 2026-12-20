//! Spectral Bears: "Whenever Spectral Bears attacks, if defending player controls no black nontoken permanents, it
//! doesn't untap during your next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SpectralBears.SpectralBearsTriggeredAbility",
    "new AttacksTriggeredAbility(new DontUntapInControllersNextUntapStepSourceEffect())",
    no_black_nontoken,
)];

/// Intervening "if": defending player controls no black nontoken permanents.
fn no_black_nontoken(game: &Game, t: &StackItem) -> bool {
    let Some(defender) = game.obj(t.card).attacking else {
        return false;
    };
    !game.battlefield.iter().any(|id| {
        let o = game.obj(*id);
        o.controller == defender && !o.token && game.colors(*id).contains(&crate::card::Color::B)
    })
}
