//! Naked Singularity: "Cumulative upkeep {3}. If tapped for mana, Plains produce {R}, Islands produce {G}, Swamps
//! produce {W}, Mountains produce {U}, and Forests produce {B} instead of any other type."

use super::*;
use crate::card::{Color, Mana};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "NakedSingularity.NakedSingularityEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)];

fn mapped_color(game: &Game, id: ObjId) -> Option<Color> {
    if game.has_subtype(id, "Plains") {
        Some(Color::R)
    } else if game.has_subtype(id, "Island") {
        Some(Color::G)
    } else if game.has_subtype(id, "Swamp") {
        Some(Color::W)
    } else if game.has_subtype(id, "Mountain") {
        Some(Color::U)
    } else if game.has_subtype(id, "Forest") {
        Some(Color::B)
    } else {
        None
    }
}

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|p| mapped_color(game, p).is_some())
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    let Some(color) = mapped_color(game, id) else {
        return false;
    };
    let count = ev
        .colorless
        .or_else(|| ev.mana.as_ref().map(|m| m.total()))
        .unwrap_or_else(|| ev.amount.max(0) as u32);
    ev.colorless = None;
    ev.mana = Some(Mana::of(color, count));
    false
}
