//! Pale Moon: "Until end of turn, if a player taps a nonbasic land for mana, it produces colorless mana instead of any
//! other type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PaleMoon.PaleMoonReplacementEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

/// Matches a nonbasic land being tapped for mana by any player.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|land| game.has_type(land, CardType::Land) && !game.has_supertype(land, "BASIC"))
}

/// Converts the produced mana to the same total amount of colorless mana.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(m) = ev.mana.as_mut() {
        let total = m.total();
        *m = crate::card::Mana::default();
        m.colorless = total;
    }
    false
}
