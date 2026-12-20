//! Ritual of Subdual: "Cumulative upkeep {2}. If a land is tapped for mana, it produces colorless mana instead of
//! any other type."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RitualOfSubdual.RitualOfSubdualReplacementEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

/// `TAPPED_FOR_MANA` of a land
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|l| game.has_type(l, CardType::Land))
}

/// Replaces all mana produced with that much colorless mana (leaving `ev.colorless` untouched if already set)
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.colorless.is_none() {
        let total = match &ev.mana {
            Some(m) => m.total(),
            None => ev.amount.max(0) as u32,
        };
        ev.mana = Some(Mana { colorless: total, ..Mana::default() });
    }
    false
}
