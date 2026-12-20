//! Infernal Darkness: "Cumulative upkeep - Pay {B} and 1 life.
//! If a land is tapped for mana, it produces {B} instead of any other type."

use super::*;
use crate::card::{Color, Mana};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "InfernalDarkness.InfernalDarknessReplacementEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

/// `TAPPED_FOR_MANA` of a land permanent.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|l| game.has_type(l, CardType::Land))
}

/// Replaces all produced mana with the same amount of {B}.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let count = ev
        .colorless
        .or_else(|| ev.mana.as_ref().map(|m| m.total()))
        .unwrap_or_else(|| ev.amount.max(0) as u32);
    ev.colorless = None;
    ev.mana = Some(Mana::of(Color::B, count));
    false
}
