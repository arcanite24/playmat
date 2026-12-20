//! Contamination: "At the beginning of your upkeep, sacrifice Contamination unless you sacrifice a creature.
//! If a land is tapped for mana, it produces {B} instead of any other type and amount."

use super::*;
use crate::card::{Color, Mana};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Contamination.ContaminationReplacementEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

/// `TAPPED_FOR_MANA` of a land permanent.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|l| game.has_type(l, CardType::Land))
}

/// Replaces the produced mana with a single {B}.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.colorless = None;
    ev.mana = Some(Mana::of(Color::B, 1));
    false
}
